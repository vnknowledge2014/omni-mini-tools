//! Audio analysis/synthesis, metronome, buffer processing and video/frame tools.

use crate::common::*;
use ab_glyph::{FontRef, PxScale};
use hound::{SampleFormat, WavSpec, WavWriter};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use imageproc::drawing::{draw_filled_rect_mut, draw_text_mut};
use imageproc::rect::Rect;
use omni_utility_core::{Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use rand::Rng as _;
use rustfft::num_complex::Complex;
use rustfft::FftPlanner;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

pub const SLUGS: &[&str] = &[
    "audio-info",
    "audio-waveform-image",
    "audio-spectrogram",
    "binaural-beats",
    "dtmf-tone-generator",
    "frequency-sweep",
    "voice-recorder",
    "webcam-recorder",
    "screen-recorder",
    "extract-video-frames",
    "video-thumbnail",
    "tone-generator",
    "noise-generator",
    "metronome",
];

static NOTO_FONT: LazyLock<Option<FontRef<'static>>> =
    LazyLock::new(|| FontRef::try_from_slice(NOTO_SANS_TTF).ok());

const FFMPEG_TIMEOUT_SECS: u64 = 20;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Result<Self> {
        let mut rng = rand::rng();
        let id: u64 = rng.random();
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{id:016x}", std::process::id()));
        std::fs::create_dir_all(&path).map_err(|e| {
            ToolError::new(
                ErrorCode::Internal,
                format!("failed to create temp directory: {e}"),
            )
        })?;
        Ok(Self { path })
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn run_ffmpeg_bounded(args: &[&str], work_dir: &std::path::Path) -> Result<()> {
    let stdout_file = std::fs::File::create(work_dir.join("ffmpeg.stdout"))
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
    let stderr_path = work_dir.join("ffmpeg.stderr");
    let stderr_file = std::fs::File::create(&stderr_path)
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;

    let mut child = Command::new("ffmpeg")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout_file))
        .stderr(Stdio::from(stderr_file))
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                ToolError::new(
                    ErrorCode::UnsupportedCodec,
                    "`ffmpeg` was not found on the system to process media",
                )
            } else {
                ToolError::new(ErrorCode::Internal, format!("failed to launch ffmpeg: {e}"))
            }
        })?;

    let deadline = Instant::now() + Duration::from_secs(FFMPEG_TIMEOUT_SECS);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    return Ok(());
                }
                let err_txt = std::fs::read_to_string(&stderr_path).unwrap_or_default();
                let tail: String = err_txt
                    .lines()
                    .rev()
                    .take(4)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join(" | ");
                let code = if tail.contains("Decoder") && tail.contains("not found")
                    || tail.contains("Unsupported")
                {
                    ErrorCode::UnsupportedCodec
                } else {
                    ErrorCode::DecodeError
                };
                return Err(ToolError::new(
                    code,
                    if tail.is_empty() {
                        format!("ffmpeg failed (exit code {:?})", status.code())
                    } else {
                        format!("ffmpeg error: {tail}")
                    },
                ));
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(ToolError::new(
                        ErrorCode::LimitExceeded,
                        format!("ffmpeg timed out after {FFMPEG_TIMEOUT_SECS}s"),
                    ));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ToolError::new(
                    ErrorCode::Internal,
                    format!("failed while waiting for ffmpeg: {e}"),
                ));
            }
        }
    }
}

// ============================================================================
// Audio helpers: WAV encoding, Symphonia decoding, stats, waveforms, STFT
// ============================================================================

fn wav_bytes(samples: &[f32], rate: u32, channels: u16) -> Result<Vec<u8>> {
    let spec = WavSpec {
        channels: channels.max(1),
        sample_rate: rate.max(1),
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = WavWriter::new(&mut cursor, spec)
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
        for s in samples {
            let clamped = if s.is_finite() {
                s.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let v = (clamped * f32::from(i16::MAX)).round() as i16;
            writer
                .write_sample(v)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
        }
        writer
            .finalize()
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    }
    Ok(cursor.into_inner())
}

fn apply_fade(samples: &mut [f32], channels: u16, rate: u32, fade_in_s: f64, fade_out_s: f64) {
    let ch = channels.max(1) as usize;
    let total_frames = samples.len() / ch;
    if total_frames == 0 {
        return;
    }
    let in_frames = ((fade_in_s * f64::from(rate)).round() as usize).min(total_frames / 2);
    let out_frames = ((fade_out_s * f64::from(rate)).round() as usize).min(total_frames / 2);
    for f in 0..in_frames {
        let g = (f as f32 + 0.5) / (in_frames as f32);
        for c in 0..ch {
            samples[f * ch + c] *= g;
        }
    }
    for f in 0..out_frames {
        let idx = total_frames - 1 - f;
        let g = (f as f32 + 0.5) / (out_frames as f32);
        for c in 0..ch {
            samples[idx * ch + c] *= g;
        }
    }
}

fn tone_waveform(freq: f64, duration: f64, rate: u32, amp: f64, waveform: &str) -> Vec<f32> {
    let n = (duration * f64::from(rate)).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / f64::from(rate);
        let phase = (freq * t).fract();
        let raw = match waveform {
            "square" => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            "triangle" => 1.0 - 4.0 * (phase - 0.5).abs(),
            "sawtooth" | "saw" => 2.0 * phase - 1.0,
            _ => (std::f64::consts::TAU * freq * t).sin(),
        };
        out.push((amp * raw) as f32);
    }
    apply_fade(&mut out, 1, rate, 0.005, 0.005);
    out
}

fn freq_to_note(freq: f64) -> Option<(String, f64, i32)> {
    if !freq.is_finite() || freq <= 0.0 {
        return None;
    }
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let midi_f = 69.0 + 12.0 * (freq / 440.0).log2();
    let midi = midi_f.round() as i32;
    let cents = ((midi_f - f64::from(midi)) * 100.0 * 10.0).round() / 10.0;
    let name_idx = midi.rem_euclid(12) as usize;
    let octave = midi.div_euclid(12) - 1;
    Some((format!("{}{octave}", NAMES[name_idx]), cents, midi))
}

struct DecodedAudio {
    samples: Vec<f32>,
    sample_rate: u32,
    channels: u16,
    codec: String,
    codec_raw: String,
    container: String,
    bits_per_sample: Option<u32>,
    tags: BTreeMap<String, String>,
    decode_errors: usize,
}

fn codec_human_name(codec: symphonia::core::codecs::CodecType) -> String {
    use symphonia::core::codecs::*;
    match codec {
        CODEC_TYPE_PCM_S16LE
        | CODEC_TYPE_PCM_S16LE_PLANAR
        | CODEC_TYPE_PCM_S16BE
        | CODEC_TYPE_PCM_S16BE_PLANAR
        | CODEC_TYPE_PCM_U16LE
        | CODEC_TYPE_PCM_U16LE_PLANAR
        | CODEC_TYPE_PCM_U16BE
        | CODEC_TYPE_PCM_U16BE_PLANAR => "PCM 16-bit".to_owned(),
        CODEC_TYPE_PCM_S24LE
        | CODEC_TYPE_PCM_S24LE_PLANAR
        | CODEC_TYPE_PCM_S24BE
        | CODEC_TYPE_PCM_S24BE_PLANAR
        | CODEC_TYPE_PCM_U24LE
        | CODEC_TYPE_PCM_U24LE_PLANAR
        | CODEC_TYPE_PCM_U24BE
        | CODEC_TYPE_PCM_U24BE_PLANAR => "PCM 24-bit".to_owned(),
        CODEC_TYPE_PCM_S32LE
        | CODEC_TYPE_PCM_S32LE_PLANAR
        | CODEC_TYPE_PCM_S32BE
        | CODEC_TYPE_PCM_S32BE_PLANAR
        | CODEC_TYPE_PCM_U32LE
        | CODEC_TYPE_PCM_U32LE_PLANAR
        | CODEC_TYPE_PCM_U32BE
        | CODEC_TYPE_PCM_U32BE_PLANAR => "PCM 32-bit".to_owned(),
        CODEC_TYPE_PCM_S8
        | CODEC_TYPE_PCM_S8_PLANAR
        | CODEC_TYPE_PCM_U8
        | CODEC_TYPE_PCM_U8_PLANAR => "PCM 8-bit".to_owned(),
        CODEC_TYPE_PCM_F32LE
        | CODEC_TYPE_PCM_F32LE_PLANAR
        | CODEC_TYPE_PCM_F32BE
        | CODEC_TYPE_PCM_F32BE_PLANAR => "PCM 32-bit float".to_owned(),
        CODEC_TYPE_PCM_F64LE
        | CODEC_TYPE_PCM_F64LE_PLANAR
        | CODEC_TYPE_PCM_F64BE
        | CODEC_TYPE_PCM_F64BE_PLANAR => "PCM 64-bit float".to_owned(),
        CODEC_TYPE_PCM_ALAW => "PCM A-law".to_owned(),
        CODEC_TYPE_PCM_MULAW => "PCM mu-law".to_owned(),
        CODEC_TYPE_MP1 => "MP1".to_owned(),
        CODEC_TYPE_MP2 => "MP2".to_owned(),
        CODEC_TYPE_MP3 => "MP3".to_owned(),
        CODEC_TYPE_AAC => "AAC".to_owned(),
        CODEC_TYPE_FLAC => "FLAC".to_owned(),
        CODEC_TYPE_VORBIS => "Vorbis".to_owned(),
        CODEC_TYPE_OPUS => "Opus".to_owned(),
        CODEC_TYPE_ALAC => "ALAC".to_owned(),
        _ => format!("{codec:?}"),
    }
}

fn sniff_audio_container(data: &[u8], filename_hint: Option<&str>) -> (&'static str, &'static str) {
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WAVE" {
        return ("wav", "WAV");
    }
    if data.starts_with(b"fLaC") {
        return ("flac", "FLAC");
    }
    if data.starts_with(b"OggS") {
        return ("ogg", "OGG");
    }
    if data.starts_with(b"ID3") || (data.len() >= 2 && data[0] == 0xFF && (data[1] & 0xE6) == 0xE2)
    {
        return ("mp3", "MP3");
    }
    if data.len() >= 2 && data[0] == 0xFF && (data[1] & 0xF6) == 0xF0 {
        return ("aac", "ADTS AAC");
    }
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        let brand = &data[8..12];
        if brand == b"M4A " || brand == b"M4B " {
            return ("m4a", "MP4/M4A");
        }
        return ("mp4", "MP4/MOV");
    }
    if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        if data.windows(4).take(64).any(|w| w == b"webm") {
            return ("webm", "WebM");
        }
        return ("mkv", "Matroska");
    }
    if let Some(ext) = filename_hint
        .and_then(|n| n.rsplit_once('.'))
        .map(|(_, e)| e)
    {
        return match ext.to_ascii_lowercase().as_str() {
            "wav" => ("wav", "WAV"),
            "mp3" => ("mp3", "MP3"),
            "flac" => ("flac", "FLAC"),
            "ogg" | "oga" => ("ogg", "OGG"),
            "aac" => ("aac", "AAC"),
            "m4a" => ("m4a", "M4A"),
            "mp4" => ("mp4", "MP4"),
            "webm" => ("webm", "WebM"),
            "mkv" => ("mkv", "MKV"),
            _ => ("", "unknown"),
        };
    }
    ("", "unknown")
}

fn collect_symphonia_tags(
    rev: &symphonia::core::meta::MetadataRevision,
    out: &mut BTreeMap<String, String>,
) {
    use symphonia::core::meta::StandardTagKey;
    for tag in rev.tags() {
        let key = match tag.std_key {
            Some(StandardTagKey::TrackTitle) => "title",
            Some(StandardTagKey::Artist) => "artist",
            Some(StandardTagKey::Album) => "album",
            Some(StandardTagKey::AlbumArtist) => "album_artist",
            Some(StandardTagKey::Genre) => "genre",
            Some(StandardTagKey::Date) | Some(StandardTagKey::ReleaseDate) => "date",
            Some(StandardTagKey::TrackNumber) => "track",
            Some(StandardTagKey::Comment) => "comment",
            Some(StandardTagKey::Encoder) => "encoder",
            _ => tag.key.as_str(),
        };
        let val = tag.value.to_string();
        if !val.trim().is_empty() {
            out.entry(key.to_owned()).or_insert(val);
        }
    }
}

fn decode_audio(data: &[u8], filename_hint: Option<&str>) -> Result<DecodedAudio> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::errors::Error as SymphErr;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let (ext_hint, container_label) = sniff_audio_container(data, filename_hint);
    let mut hint = Hint::new();
    if !ext_hint.is_empty() {
        hint.with_extension(ext_hint);
    }

    let cursor = Cursor::new(data.to_vec());
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
    let mut probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("audio: {e}")))?;

    let mut tags = BTreeMap::new();
    if let Some(md) = probed.metadata.get() {
        if let Some(rev) = md.current() {
            collect_symphonia_tags(rev, &mut tags);
        }
    }
    let mut format = probed.format;
    if let Some(rev) = format.metadata().current() {
        collect_symphonia_tags(rev, &mut tags);
    }

    let track = format
        .default_track()
        .ok_or_else(|| ToolError::new(ErrorCode::DecodeError, "no audio track found"))?;
    let rate = track.codec_params.sample_rate.unwrap_or(44100);
    let channels = track.codec_params.channels.map_or(1, |c| c.count() as u16);
    let codec_type = track.codec_params.codec;
    let codec_name = codec_human_name(codec_type);
    let codec_raw = format!("{codec_type:?}");
    let bits_per_sample = track.codec_params.bits_per_sample;
    let track_id = track.id;

    let mut decoder = match symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
    {
        Ok(d) => d,
        Err(SymphErr::Unsupported(_)) => {
            // Bounded ffmpeg fallback for codecs inside MP4/WebM/OGG (e.g. Opus/ALAC).
            if let Ok((samples, ff_rate, ff_ch)) = decode_audio_via_ffmpeg(data, ext_hint) {
                return Ok(DecodedAudio {
                    samples,
                    sample_rate: ff_rate,
                    channels: ff_ch,
                    codec: codec_name,
                    codec_raw,
                    container: container_label.to_owned(),
                    bits_per_sample,
                    tags,
                    decode_errors: 0,
                });
            }
            return Err(ToolError::new(
                ErrorCode::UnsupportedCodec,
                format!("unsupported audio codec `{codec_name}`"),
            ));
        }
        Err(e) => return Err(ToolError::new(ErrorCode::DecodeError, e.to_string())),
    };

    let mut samples = Vec::new();
    let mut decode_errors = 0usize;
    loop {
        match format.next_packet() {
            Ok(packet) => {
                if packet.track_id() != track_id {
                    continue;
                }
                match decoder.decode(&packet) {
                    Ok(decoded) => {
                        let spec = *decoded.spec();
                        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                        buf.copy_interleaved_ref(decoded);
                        samples.extend_from_slice(buf.samples());
                    }
                    Err(SymphErr::DecodeError(_)) => {
                        decode_errors += 1;
                    }
                    Err(SymphErr::ResetRequired) => {
                        decoder.reset();
                    }
                    Err(_) => break,
                }
            }
            Err(SymphErr::IoError(ref e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(_) => break,
        }
    }
    if let Some(rev) = format.metadata().skip_to_latest() {
        collect_symphonia_tags(rev, &mut tags);
    }

    Ok(DecodedAudio {
        samples,
        sample_rate: rate,
        channels,
        codec: codec_name,
        codec_raw,
        container: container_label.to_owned(),
        bits_per_sample,
        tags,
        decode_errors,
    })
}

fn decode_audio_via_ffmpeg(data: &[u8], ext_hint: &str) -> Result<(Vec<f32>, u32, u16)> {
    let dir = TempDirGuard::new("omni-utility-ff-aud")?;
    let ext = if ext_hint.is_empty() { "bin" } else { ext_hint };
    let in_path = dir.path.join(format!("input.{ext}"));
    let out_path = dir.path.join("out.wav");
    std::fs::write(&in_path, data)
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
    let in_s = in_path.to_string_lossy().into_owned();
    let out_s = out_path.to_string_lossy().into_owned();
    run_ffmpeg_bounded(
        &[
            "-y",
            "-v",
            "error",
            "-i",
            &in_s,
            "-vn",
            "-c:a",
            "pcm_s16le",
            &out_s,
        ],
        &dir.path,
    )?;
    let reader = hound::WavReader::open(&out_path)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
    let spec = reader.spec();
    let samples: Vec<f32> = reader
        .into_samples::<i16>()
        .filter_map(std::result::Result::ok)
        .map(|s| f32::from(s) / f32::from(i16::MAX))
        .collect();
    Ok((samples, spec.sample_rate, spec.channels))
}

fn to_mono(samples: &[f32], channels: u16) -> Vec<f32> {
    let ch = channels.max(1) as usize;
    if ch == 1 {
        return samples.to_vec();
    }
    let frames = samples.len() / ch;
    let mut mono = Vec::with_capacity(frames);
    let inv = 1.0 / ch as f32;
    for frame in samples.chunks_exact(ch) {
        let sum: f32 = frame.iter().copied().sum();
        mono.push(sum * inv);
    }
    mono
}

fn sanitize_svg_color(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('#')
        && matches!(trimmed.len(), 4 | 5 | 7 | 9)
        && trimmed[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return trimmed.to_owned();
    }
    if !trimmed.is_empty()
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '(' | ')' | ',' | '.' | '%' | ' '))
    {
        return html_escape(trimmed);
    }
    fallback.to_owned()
}

struct WaveformStyle<'a> {
    width: u32,
    height: u32,
    style: &'a str,
    fg: &'a str,
    bg: &'a str,
    transparent: bool,
    bar_width: u32,
    gap: u32,
    show_rms: bool,
}

fn render_waveform_svg(mono: &[f32], cfg: &WaveformStyle<'_>) -> String {
    let width = cfg.width;
    let height = cfg.height;
    let bar_width = cfg.bar_width;
    let fg_c = sanitize_svg_color(cfg.fg, "#2dd4bf");
    let bg_c = sanitize_svg_color(cfg.bg, "#0b1220");
    let bg_rect = if cfg.transparent {
        String::new()
    } else {
        format!(r#"<rect width="100%" height="100%" fill="{bg_c}"/>"#)
    };
    let mid = height as f64 / 2.0;
    if mono.is_empty() {
        return format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{bg_rect}<line x1="0" y1="{mid}" x2="{width}" y2="{mid}" stroke="{fg_c}" stroke-width="1"/></svg>"##
        );
    }

    match cfg.style {
        "bars" => {
            let step = (bar_width + cfg.gap).max(2) as usize;
            let num_bars = (width as usize / step).max(1);
            let mut rects = String::new();
            for i in 0..num_bars {
                let start = i * mono.len() / num_bars;
                let end = ((i + 1) * mono.len() / num_bars)
                    .max(start + 1)
                    .min(mono.len());
                let peak = mono[start..end].iter().fold(0f32, |a, b| a.max(b.abs()));
                let h = (f64::from(peak) * height as f64 * 0.9).max(2.0);
                let x = i * step;
                let y = mid - h / 2.0;
                rects.push_str(&format!(
                    r#"<rect x="{x}" y="{y:.1}" width="{bar_width}" height="{h:.1}" rx="1" fill="{fg_c}"/>"#
                ));
            }
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{bg_rect}{rects}</svg>"##
            )
        }
        "line" => {
            let points = (width as usize).clamp(64, 1200).min(mono.len().max(2));
            let mut path = String::new();
            for i in 0..points {
                let idx = (i * (mono.len() - 1)) / (points - 1).max(1);
                let x = i as f64 / (points - 1).max(1) as f64 * width as f64;
                let y = mid - f64::from(mono[idx]) * mid * 0.9;
                path.push_str(&format!(
                    "{}{:.1},{:.1} ",
                    if i == 0 { "M" } else { "L" },
                    x,
                    y
                ));
            }
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{bg_rect}<line x1="0" y1="{mid}" x2="{width}" y2="{mid}" stroke="#334155" stroke-width="1"/><path d="{path}" fill="none" stroke="{fg_c}" stroke-width="2"/></svg>"##
            )
        }
        _ => {
            let points = (width as usize / 2).clamp(32, 600);
            let mut upper = String::new();
            let mut lower = String::new();
            let mut rms_up = String::new();
            let mut rms_lo = String::new();
            let mut rms_pts = Vec::with_capacity(points);
            for i in 0..points {
                let start = i * mono.len() / points;
                let end = ((i + 1) * mono.len() / points)
                    .max(start + 1)
                    .min(mono.len());
                let slice = &mono[start..end];
                let peak = slice.iter().fold(0f32, |a, b| a.max(b.abs()));
                let rms =
                    (slice.iter().map(|s| s * s).sum::<f32>() / slice.len().max(1) as f32).sqrt();
                let x = i as f64 / (points - 1).max(1) as f64 * width as f64;
                let yp = mid - f64::from(peak) * mid * 0.9;
                upper.push_str(&format!(
                    "{}{:.1},{:.1} ",
                    if i == 0 { "M" } else { "L" },
                    x,
                    yp
                ));
                rms_pts.push((x, peak, rms));
            }
            for (x, peak, _) in rms_pts.iter().rev() {
                let yn = mid + f64::from(*peak) * mid * 0.9;
                lower.push_str(&format!("L{x:.1},{yn:.1} "));
            }
            let rms_path = if cfg.show_rms {
                for (i, (x, _, r)) in rms_pts.iter().enumerate() {
                    let y = mid - f64::from(*r) * mid * 0.9;
                    rms_up.push_str(&format!("{}{x:.1},{y:.1} ", if i == 0 { "M" } else { "L" }));
                }
                for (x, _, r) in rms_pts.iter().rev() {
                    let y = mid + f64::from(*r) * mid * 0.9;
                    rms_lo.push_str(&format!("L{x:.1},{y:.1} "));
                }
                format!(r#"<path d="{rms_up}{rms_lo}Z" fill="{fg_c}" opacity="0.95"/>"#)
            } else {
                String::new()
            };
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{bg_rect}<path d="{upper}{lower}Z" fill="{fg_c}" opacity="0.45"/>{rms_path}<line x1="0" y1="{mid}" x2="{width}" y2="{mid}" stroke="#94a3b8" stroke-width="1" opacity="0.5"/></svg>"##
            )
        }
    }
}

fn svg_to_png(svg: &str, width: u32, height: u32) -> Result<Vec<u8>> {
    let tree = resvg::usvg::Tree::from_str(svg, &usvg_options())
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| ToolError::new(ErrorCode::Internal, "pixmap"))?;
    let sx = width as f32 / tree.size().width().max(1.0);
    let sy = height as f32 / tree.size().height().max(1.0);
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );
    pixmap
        .encode_png()
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))
}

fn colormap_rgb(t: f32, scheme: &str) -> Rgba<u8> {
    let x = t.clamp(0.0, 1.0);
    match scheme {
        "grayscale" | "gray" => {
            let v = (x * 255.0).round() as u8;
            Rgba([v, v, v, 255])
        }
        "viridis" => {
            let stops: [(f32, [f32; 3]); 5] = [
                (0.0, [68.0, 1.0, 84.0]),
                (0.25, [59.0, 82.0, 139.0]),
                (0.5, [33.0, 145.0, 140.0]),
                (0.75, [94.0, 201.0, 98.0]),
                (1.0, [253.0, 231.0, 37.0]),
            ];
            lerp_stops(&stops, x)
        }
        "magma" => {
            let stops: [(f32, [f32; 3]); 5] = [
                (0.0, [0.0, 0.0, 4.0]),
                (0.25, [81.0, 18.0, 124.0]),
                (0.5, [183.0, 55.0, 121.0]),
                (0.75, [252.0, 137.0, 97.0]),
                (1.0, [252.0, 253.0, 191.0]),
            ];
            lerp_stops(&stops, x)
        }
        _ => {
            // Inferno colormap
            let stops: [(f32, [f32; 3]); 6] = [
                (0.0, [0.0, 0.0, 4.0]),
                (0.2, [40.0, 11.0, 84.0]),
                (0.4, [130.0, 32.0, 108.0]),
                (0.6, [212.0, 72.0, 66.0]),
                (0.8, [250.0, 158.0, 11.0]),
                (1.0, [252.0, 255.0, 164.0]),
            ];
            lerp_stops(&stops, x)
        }
    }
}

fn lerp_stops(stops: &[(f32, [f32; 3])], x: f32) -> Rgba<u8> {
    for w in stops.windows(2) {
        if x <= w[1].0 {
            let span = (w[1].0 - w[0].0).max(1e-6);
            let u = (x - w[0].0) / span;
            let r = (w[0].1[0] + (w[1].1[0] - w[0].1[0]) * u).round() as u8;
            let g = (w[0].1[1] + (w[1].1[1] - w[0].1[1]) * u).round() as u8;
            let b = (w[0].1[2] + (w[1].1[2] - w[0].1[2]) * u).round() as u8;
            return Rgba([r, g, b, 255]);
        }
    }
    let last = stops.last().map_or([255.0; 3], |s| s.1);
    Rgba([last[0] as u8, last[1] as u8, last[2] as u8, 255])
}

struct SpectrumConfig<'a> {
    fft_size: usize,
    spec_width: u32,
    spec_height: u32,
    log_scale: bool,
    dyn_range_db: f32,
    colormap: &'a str,
}

fn compute_spectrum_and_spectrogram(
    mono: &[f32],
    rate: u32,
    cfg: &SpectrumConfig<'_>,
) -> Result<(String, Vec<u8>, f64)> {
    let n = cfg.fft_size.next_power_of_two().clamp(64, 8192);
    let bins = n / 2;
    let hann: Vec<f32> = (0..n)
        .map(|i| 0.5 * (1.0 - (std::f32::consts::TAU * i as f32 / (n - 1).max(1) as f32).cos()))
        .collect();
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);

    // 1) Average / peak-energy Hann-windowed 1D spectrum for spectrum.svg and peak_hz.
    let mut avg_mags = vec![0.0f64; bins];
    let frame_step = (mono.len() / 16).max(n / 2).max(1);
    let mut frames_counted = 0usize;
    let mut pos = 0usize;
    while pos < mono.len().max(1) {
        let mut buf: Vec<Complex<f32>> = (0..n)
            .map(|i| {
                let s = mono.get(pos + i).copied().unwrap_or(0.0);
                Complex::new(s * hann[i], 0.0)
            })
            .collect();
        fft.process(&mut buf);
        for b in 1..bins {
            avg_mags[b] += f64::from(buf[b].norm());
        }
        frames_counted += 1;
        if mono.len() <= n || frames_counted >= 32 {
            break;
        }
        pos += frame_step;
    }

    let mut max_i = 1usize;
    let mut max_v = 0.0f64;
    for (i, &m) in avg_mags.iter().enumerate().skip(1) {
        if m > max_v {
            max_v = m;
            max_i = i;
        }
    }
    let peak_hz = if max_v <= 1e-12 || mono.is_empty() {
        0.0
    } else if max_i > 1 && max_i + 1 < bins {
        // Parabolic interpolation around peak bin for sub-bin frequency precision.
        let y0 = avg_mags[max_i - 1].max(1e-12).ln();
        let y1 = avg_mags[max_i].max(1e-12).ln();
        let y2 = avg_mags[max_i + 1].max(1e-12).ln();
        let denom = y0 - 2.0 * y1 + y2;
        let delta = if denom.abs() > 1e-12 {
            0.5 * (y0 - y2) / denom
        } else {
            0.0
        };
        (max_i as f64 + delta.clamp(-0.5, 0.5)) * f64::from(rate) / n as f64
    } else {
        max_i as f64 * f64::from(rate) / n as f64
    };

    // Build 1D spectrum SVG (480px tall, 1200px wide).
    let svg_w = 1200u32;
    let svg_h = 480u32;
    let scale = max_v.max(1e-6);
    let mut path = String::new();
    let sample_bins = bins.min(600);
    for idx in 0..sample_bins {
        let bin_idx = 1 + (idx * (bins - 1)) / sample_bins.max(1);
        let mag = avg_mags[bin_idx];
        let x = idx as f64 / (sample_bins - 1).max(1) as f64 * svg_w as f64;
        let norm = (mag / scale).clamp(0.0, 1.0);
        let y = svg_h as f64 - norm * svg_h as f64 * 0.88 - 20.0;
        path.push_str(&format!(
            "{}{:.1},{:.1} ",
            if idx == 0 { "M" } else { "L" },
            x,
            y
        ));
    }
    let nyquist = rate / 2;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{svg_w}" height="{svg_h}" viewBox="0 0 {svg_w} {svg_h}"><rect width="100%" height="100%" fill="#0b1220"/><path d="{path}" fill="none" stroke="#f59e0b" stroke-width="2"/><text x="14" y="24" font-family="Noto Sans, sans-serif" font-size="14" fill="#e2e8f0">Peak: {peak_hz:.1} Hz | Nyquist: {nyquist} Hz</text></svg>"##
    );

    // 2) Compute full 2D STFT time-frequency spectrogram PNG.
    let cols = cfg.spec_width as usize;
    let rows = cfg.spec_height as usize;
    let mut db_grid = vec![-120.0f32; cols * rows];
    let mut global_peak_db = -120.0f32;
    let min_hz = 20.0f64.min(f64::from(nyquist).max(1.0) * 0.5);
    let max_hz = f64::from(nyquist).max(min_hz + 1.0);

    // Precompute frequency bin index for each pixel row (bottom = low freq, top = high freq).
    let row_bins: Vec<usize> = (0..rows)
        .map(|y| {
            let frac = 1.0 - (y as f64 / (rows - 1).max(1) as f64);
            let hz = if cfg.log_scale {
                min_hz * (max_hz / min_hz).powf(frac)
            } else {
                frac * max_hz
            };
            ((hz * n as f64 / f64::from(rate)).round() as usize).clamp(0, bins - 1)
        })
        .collect();

    let norm_factor = (n as f32) * 0.5;
    for col in 0..cols {
        let start = if mono.len() <= n {
            0
        } else {
            (col * (mono.len() - n)) / (cols - 1).max(1)
        };
        let mut buf: Vec<Complex<f32>> = (0..n)
            .map(|i| {
                let s = mono.get(start + i).copied().unwrap_or(0.0);
                Complex::new(s * hann[i], 0.0)
            })
            .collect();
        fft.process(&mut buf);

        for (y, &bin) in row_bins.iter().enumerate() {
            let mag = (buf[bin].norm() / norm_factor).max(1e-7);
            let db = 20.0 * mag.log10();
            if db > global_peak_db {
                global_peak_db = db;
            }
            db_grid[y * cols + col] = db;
        }
    }

    let floor_db = global_peak_db - cfg.dyn_range_db;
    let mut img = RgbaImage::new(cfg.spec_width, cfg.spec_height);
    for y in 0..rows {
        for x in 0..cols {
            let db = db_grid[y * cols + x];
            let norm = ((db - floor_db) / cfg.dyn_range_db.max(1.0)).clamp(0.0, 1.0);
            img.put_pixel(x as u32, y as u32, colormap_rgb(norm, cfg.colormap));
        }
    }
    let mut png_buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut png_buf, ImageFormat::Png)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;

    Ok((svg, png_buf.into_inner(), (peak_hz * 100.0).round() / 100.0))
}

fn linear_resample(samples: &[f32], channels: u16, src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if src_rate == dst_rate || samples.is_empty() || src_rate == 0 || dst_rate == 0 {
        return samples.to_vec();
    }
    let ch = channels.max(1) as usize;
    let src_frames = samples.len() / ch;
    if src_frames < 2 {
        return samples.to_vec();
    }
    let dst_frames = ((src_frames as f64 * f64::from(dst_rate)) / f64::from(src_rate))
        .round()
        .max(1.0) as usize;
    let ratio = f64::from(src_rate) / f64::from(dst_rate);
    let mut out = Vec::with_capacity(dst_frames * ch);
    for i in 0..dst_frames {
        let pos = (i as f64 * ratio).min((src_frames - 1) as f64);
        let i0 = pos.floor() as usize;
        let i1 = (i0 + 1).min(src_frames - 1);
        let frac = (pos - i0 as f64) as f32;
        for c in 0..ch {
            let s0 = samples[i0 * ch + c];
            let s1 = samples[i1 * ch + c];
            out.push(s0 + (s1 - s0) * frac);
        }
    }
    out
}

// ============================================================================
// Pure-Rust Video Container Metadata Parsers (ISO BMFF MP4/MOV + EBML WebM/MKV)
// ============================================================================

#[derive(Default)]
struct VideoMeta {
    container: String,
    duration_secs: Option<f64>,
    width: Option<u32>,
    height: Option<u32>,
    video_codec: Option<String>,
    audio_codec: Option<String>,
}

fn looks_like_video_container(data: &[u8]) -> bool {
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        let b = &data[8..12];
        // Exclude still image HEIC/AVIF brands.
        return !matches!(b, b"avif" | b"avis" | b"heic" | b"heix" | b"mif1" | b"msf1");
    }
    if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return true;
    }
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"AVI " {
        return true;
    }
    if data.starts_with(b"FLV\x01") {
        return true;
    }
    false
}

fn parse_mp4_boxes(buf: &[u8], meta: &mut VideoMeta, depth: usize) {
    if depth > 8 {
        return;
    }
    let mut i = 0usize;
    while i + 8 <= buf.len() {
        let sz32 = u32::from_be_bytes([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]);
        let typ = &buf[i + 4..i + 8];
        let (hdr, size): (usize, usize) = if sz32 == 1 {
            if i + 16 > buf.len() {
                break;
            }
            let sz64 = u64::from_be_bytes([
                buf[i + 8],
                buf[i + 9],
                buf[i + 10],
                buf[i + 11],
                buf[i + 12],
                buf[i + 13],
                buf[i + 14],
                buf[i + 15],
            ]);
            (16, usize::try_from(sz64).unwrap_or(usize::MAX))
        } else if sz32 == 0 {
            (8, buf.len() - i)
        } else {
            (8, sz32 as usize)
        };
        if size < hdr || i.saturating_add(size) > buf.len() {
            break;
        }
        let payload = &buf[i + hdr..i + size];
        match typ {
            b"ftyp" if payload.len() >= 4 => {
                let brand = String::from_utf8_lossy(&payload[0..4]).trim().to_owned();
                meta.container = match brand.as_str() {
                    "qt" => "QuickTime MOV".to_owned(),
                    _ => format!("ISO BMFF ({brand})"),
                };
            }
            b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" => {
                parse_mp4_boxes(payload, meta, depth + 1);
            }
            b"mvhd" if !payload.is_empty() => {
                let ver = payload[0];
                if ver == 0 && payload.len() >= 20 {
                    let ts =
                        u32::from_be_bytes([payload[12], payload[13], payload[14], payload[15]]);
                    let dur =
                        u32::from_be_bytes([payload[16], payload[17], payload[18], payload[19]]);
                    if ts > 0 {
                        meta.duration_secs =
                            Some((f64::from(dur) / f64::from(ts) * 1000.0).round() / 1000.0);
                    }
                } else if ver == 1 && payload.len() >= 32 {
                    let ts =
                        u32::from_be_bytes([payload[20], payload[21], payload[22], payload[23]]);
                    let dur = u64::from_be_bytes([
                        payload[24],
                        payload[25],
                        payload[26],
                        payload[27],
                        payload[28],
                        payload[29],
                        payload[30],
                        payload[31],
                    ]);
                    if ts > 0 {
                        meta.duration_secs =
                            Some((dur as f64 / f64::from(ts) * 1000.0).round() / 1000.0);
                    }
                }
            }
            b"tkhd" if !payload.is_empty() => {
                let ver = payload[0];
                let off = if ver == 1 { 88 } else { 76 };
                if payload.len() >= off + 8 {
                    let w = u16::from_be_bytes([payload[off], payload[off + 1]]) as u32;
                    let h = u16::from_be_bytes([payload[off + 4], payload[off + 5]]) as u32;
                    if w > 0 && h > 0 && meta.width.is_none() {
                        meta.width = Some(w);
                        meta.height = Some(h);
                    }
                }
            }
            b"stsd" if payload.len() >= 16 => {
                let entry_type = &payload[12..16];
                let name = String::from_utf8_lossy(entry_type).into_owned();
                if matches!(
                    entry_type,
                    b"avc1" | b"avc3" | b"hvc1" | b"hev1" | b"vp08" | b"vp09" | b"av01" | b"mp4v"
                ) {
                    meta.video_codec.get_or_insert(name);
                    if payload.len() >= 44 && meta.width.is_none() {
                        let w = u16::from_be_bytes([payload[32], payload[33]]) as u32;
                        let h = u16::from_be_bytes([payload[34], payload[35]]) as u32;
                        if w > 0 && h > 0 {
                            meta.width = Some(w);
                            meta.height = Some(h);
                        }
                    }
                } else if matches!(
                    entry_type,
                    b"mp4a" | b"Opus" | b"ac-3" | b"ec-3" | b"alac" | b"fLaC"
                ) {
                    meta.audio_codec.get_or_insert(name);
                }
            }
            _ => {}
        }
        i += size;
    }
}

fn read_ebml_vint(buf: &[u8], pos: usize, mask_leading: bool) -> Option<(u64, usize)> {
    let first = *buf.get(pos)?;
    if first == 0 {
        return None;
    }
    let width = first.leading_zeros() as usize + 1;
    if width > 8 || pos + width > buf.len() {
        return None;
    }
    let mut val = if mask_leading {
        u64::from(first & (0xFFu8 >> width))
    } else {
        u64::from(first)
    };
    for &b in &buf[pos + 1..pos + width] {
        val = (val << 8) | u64::from(b);
    }
    Some((val, width))
}

fn parse_ebml_elements(buf: &[u8], meta: &mut VideoMeta, timecode_scale: &mut u64, depth: usize) {
    if depth > 6 {
        return;
    }
    let mut i = 0usize;
    while i < buf.len() {
        let Some((id, id_len)) = read_ebml_vint(buf, i, false) else {
            break;
        };
        let Some((size, sz_len)) = read_ebml_vint(buf, i + id_len, true) else {
            break;
        };
        let start = i + id_len + sz_len;
        let end = if size == u64::MAX || size > (buf.len() - start) as u64 {
            // Segment often uses unknown or full remaining size.
            if matches!(id, 0x1853_8067 | 0x1A45_DFA3) {
                buf.len()
            } else {
                break;
            }
        } else {
            start + size as usize
        };
        let payload = &buf[start..end];
        match id {
            // EBML Header, Segment, Info, Tracks, TrackEntry, Video
            0x1A45_DFA3 | 0x1853_8067 | 0x1549_A966 | 0x1654_AE6B | 0xAE | 0xE0 => {
                parse_ebml_elements(payload, meta, timecode_scale, depth + 1);
            }
            0x4282 => {
                let s = String::from_utf8_lossy(payload)
                    .trim_end_matches('\0')
                    .to_owned();
                meta.container = match s.as_str() {
                    "webm" => "WebM".to_owned(),
                    _ => format!("Matroska ({s})"),
                };
            }
            0x002A_D7B1 if !payload.is_empty() && payload.len() <= 8 => {
                let mut v = 0u64;
                for &b in payload {
                    v = (v << 8) | u64::from(b);
                }
                if v > 0 {
                    *timecode_scale = v;
                }
            }
            0x4489 => {
                let raw = if payload.len() == 4 {
                    f64::from(f32::from_be_bytes([
                        payload[0], payload[1], payload[2], payload[3],
                    ]))
                } else if payload.len() == 8 {
                    f64::from_be_bytes([
                        payload[0], payload[1], payload[2], payload[3], payload[4], payload[5],
                        payload[6], payload[7],
                    ])
                } else {
                    0.0
                };
                if raw > 0.0 {
                    let secs = raw * (*timecode_scale as f64) / 1_000_000_000.0;
                    meta.duration_secs = Some((secs * 1000.0).round() / 1000.0);
                }
            }
            0x86 => {
                let cid = String::from_utf8_lossy(payload)
                    .trim_end_matches('\0')
                    .to_owned();
                if cid.starts_with("V_") {
                    meta.video_codec.get_or_insert(cid);
                } else if cid.starts_with("A_") {
                    meta.audio_codec.get_or_insert(cid);
                }
            }
            0xB0 if !payload.is_empty() && payload.len() <= 4 => {
                let mut v = 0u32;
                for &b in payload {
                    v = (v << 8) | u32::from(b);
                }
                if v > 0 {
                    meta.width.get_or_insert(v);
                }
            }
            0xBA if !payload.is_empty() && payload.len() <= 4 => {
                let mut v = 0u32;
                for &b in payload {
                    v = (v << 8) | u32::from(b);
                }
                if v > 0 {
                    meta.height.get_or_insert(v);
                }
            }
            _ => {}
        }
        i = end;
    }
}

fn parse_video_metadata(data: &[u8]) -> VideoMeta {
    let mut meta = VideoMeta::default();
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        parse_mp4_boxes(data, &mut meta, 0);
    } else if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        meta.container = "Matroska/WebM".to_owned();
        let mut scale = 1_000_000u64;
        parse_ebml_elements(data, &mut meta, &mut scale, 0);
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"AVI " {
        meta.container = "AVI".to_owned();
    } else {
        meta.container = "unknown".to_owned();
    }
    meta
}

fn encode_image_bytes(
    img: &DynamicImage,
    fmt: &str,
    quality: u8,
) -> Result<(Vec<u8>, &'static str, &'static str)> {
    let mut buf = Cursor::new(Vec::new());
    match fmt.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => {
            let rgb = img.to_rgb8();
            let mut enc =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality.clamp(1, 100));
            enc.encode(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            Ok((buf.into_inner(), "image/jpeg", "jpg"))
        }
        "webp" => {
            let rgba = img.to_rgba8();
            let enc = image::codecs::webp::WebPEncoder::new_lossless(&mut buf);
            image::ImageEncoder::write_image(
                enc,
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            Ok((buf.into_inner(), "image/webp", "webp"))
        }
        _ => {
            img.write_to(&mut buf, ImageFormat::Png)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            Ok((buf.into_inner(), "image/png", "png"))
        }
    }
}

fn format_timestamp(secs: f64) -> String {
    let total_ms = (secs.max(0.0) * 1000.0).round() as u64;
    let mins = (total_ms / 1000) / 60;
    let s = (total_ms / 1000) % 60;
    let tenths = (total_ms % 1000) / 100;
    format!("{mins:02}:{s:02}.{tenths}")
}

fn render_contact_sheet(
    items: &[(DynamicImage, Option<f64>)],
    cols: u32,
    rows: u32,
    cell_w: u32,
    cell_h: u32,
    header: &str,
) -> DynamicImage {
    let pad = 8u32;
    let header_h = 38u32;
    let total_w = cols * cell_w + (cols + 1) * pad;
    let total_h = header_h + rows * cell_h + (rows + 1) * pad;
    let mut canvas = RgbaImage::from_pixel(total_w, total_h, Rgba([15, 23, 42, 255]));
    draw_filled_rect_mut(
        &mut canvas,
        Rect::at(0, 0).of_size(total_w, header_h),
        Rgba([30, 41, 59, 255]),
    );
    if let Some(font) = NOTO_FONT.as_ref() {
        draw_text_mut(
            &mut canvas,
            Rgba([241, 245, 249, 255]),
            12,
            10,
            PxScale::from(16.0),
            font,
            header,
        );
    }

    for (idx, (frame, ts)) in items.iter().take((cols * rows) as usize).enumerate() {
        let r = (idx as u32) / cols;
        let c = (idx as u32) % cols;
        let x0 = pad + c * (cell_w + pad);
        let y0 = header_h + pad + r * (cell_h + pad);
        let fitted = crate::image::fit_cover_public(frame, cell_w, cell_h).to_rgba8();
        image::imageops::overlay(&mut canvas, &fitted, i64::from(x0), i64::from(y0));
        if let Some(sec) = ts {
            let label = format_timestamp(*sec);
            let badge_w = (label.len() as u32 * 8 + 10).min(cell_w);
            let badge_h = 20u32;
            let bx = (x0 + cell_w).saturating_sub(badge_w + 4);
            let by = (y0 + cell_h).saturating_sub(badge_h + 4);
            draw_filled_rect_mut(
                &mut canvas,
                Rect::at(bx as i32, by as i32).of_size(badge_w, badge_h),
                Rgba([2, 6, 23, 210]),
            );
            if let Some(font) = NOTO_FONT.as_ref() {
                draw_text_mut(
                    &mut canvas,
                    Rgba([248, 250, 252, 255]),
                    bx as i32 + 5,
                    by as i32 + 3,
                    PxScale::from(13.0),
                    font,
                    &label,
                );
            }
        }
    }
    DynamicImage::ImageRgba8(canvas)
}

struct FrameExtractConfig<'a> {
    count: usize,
    interval_secs: Option<f64>,
    fps: Option<f64>,
    start_secs: f64,
    duration_limit: Option<f64>,
    scale_w: Option<u32>,
    scale_h: Option<u32>,
    out_fmt: &'a str,
}

fn extract_video_frames_ffmpeg(
    video_bytes: &[u8],
    meta: &VideoMeta,
    cfg: &FrameExtractConfig<'_>,
) -> Result<Vec<(Vec<u8>, f64)>> {
    let dir = TempDirGuard::new("omni-utility-ff-vid")?;
    let in_path = dir.path.join("input.bin");
    std::fs::write(&in_path, video_bytes)
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
    let in_s = in_path.to_string_lossy().into_owned();
    let ext = match cfg.out_fmt {
        "jpg" | "jpeg" => "jpg",
        _ => "png",
    };
    let out_pattern = dir.path.join(format!("frame-%04d.{ext}"));
    let out_s = out_pattern.to_string_lossy().into_owned();

    let start_secs = cfg.start_secs;
    let mut args: Vec<String> = vec!["-y".to_owned(), "-v".to_owned(), "error".to_owned()];
    if start_secs > 0.0 {
        args.push("-ss".to_owned());
        args.push(format!("{start_secs:.3}"));
    }
    args.push("-i".to_owned());
    args.push(in_s);
    if let Some(dur) = cfg.duration_limit.filter(|d| *d > 0.0) {
        args.push("-t".to_owned());
        args.push(format!("{dur:.3}"));
    }

    let mut filters = Vec::new();
    let eff_fps = if let Some(f) = cfg.fps.filter(|f| *f > 0.0) {
        f.clamp(0.05, 30.0)
    } else if let Some(iv) = cfg.interval_secs.filter(|iv| *iv > 0.0) {
        (1.0 / iv).clamp(0.05, 30.0)
    } else if let Some(dur) = meta.duration_secs.filter(|d| *d > 0.1) {
        let span = dur.saturating_sub_f64(start_secs).max(0.1);
        (cfg.count as f64 / span).clamp(0.05, 30.0)
    } else {
        1.0
    };
    filters.push(format!("fps={eff_fps:.4}"));
    if let (Some(w), Some(h)) = (cfg.scale_w, cfg.scale_h) {
        filters.push(format!("scale={w}:{h}"));
    } else if let Some(w) = cfg.scale_w {
        filters.push(format!("scale={w}:-2"));
    }

    args.push("-vf".to_owned());
    args.push(filters.join(","));
    args.push("-frames:v".to_owned());
    args.push(cfg.count.clamp(1, 100).to_string());
    args.push(out_s);

    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_ffmpeg_bounded(&arg_refs, &dir.path)?;

    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir.path)
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?
        .filter_map(std::result::Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| n.starts_with("frame-"))
        })
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "no video frames could be extracted",
        ));
    }

    let mut frames = Vec::with_capacity(files.len());
    for (idx, path) in files.into_iter().enumerate() {
        let b =
            std::fs::read(&path).map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
        let ts = start_secs + (idx as f64) / eff_fps;
        frames.push((b, ts));
    }
    Ok(frames)
}

trait SaturatingSubF64 {
    fn saturating_sub_f64(self, rhs: f64) -> f64;
}
impl SaturatingSubF64 for f64 {
    fn saturating_sub_f64(self, rhs: f64) -> f64 {
        (self - rhs).max(0.0)
    }
}

/// Run a media tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let rate = u64_or(input, "sample_rate", 44100).clamp(8000, 192_000) as u32;
    let duration = f64_or(input, "duration", 1.0).clamp(0.01, 120.0);
    let out: Value = match slug {
        "audio-info" | "audio-waveform-image" | "audio-spectrogram" => {
            let data = bytes(input, opts)?;
            let fname_hint = str_field(input, &["filename", "name"]);
            let dec = decode_audio(&data, fname_hint)?;
            let ch = dec.channels.max(1) as usize;
            let frames = dec.samples.len() / ch;
            let dur = if dec.sample_rate > 0 {
                frames as f64 / f64::from(dec.sample_rate)
            } else {
                0.0
            };
            let mono = to_mono(&dec.samples, dec.channels);

            if slug == "audio-info" {
                let mut peak = 0.0f64;
                let mut sum_sq = 0.0f64;
                let mut sum = 0.0f64;
                let mut clipping = 0usize;
                let mut silent = 0usize;
                let mut ch_peaks = vec![0.0f64; ch];
                let mut ch_sq = vec![0.0f64; ch];
                for frame in dec.samples.chunks_exact(ch) {
                    for (ci, &s) in frame.iter().enumerate() {
                        let sd = f64::from(s);
                        let abs = sd.abs();
                        if abs > peak {
                            peak = abs;
                        }
                        if abs > ch_peaks[ci] {
                            ch_peaks[ci] = abs;
                        }
                        if abs >= 0.9999 {
                            clipping += 1;
                        }
                        if abs < 1e-4 {
                            silent += 1;
                        }
                        sum += sd;
                        sum_sq += sd * sd;
                        ch_sq[ci] += sd * sd;
                    }
                }
                let n_samples = dec.samples.len().max(1) as f64;
                let rms = (sum_sq / n_samples).sqrt();
                let to_dbfs = |v: f64| -> Value {
                    if v <= 1e-9 {
                        Value::Null
                    } else {
                        json!(((20.0 * v.log10()) * 100.0).round() / 100.0)
                    }
                };
                let crest_db = if rms > 1e-9 && peak > 1e-9 {
                    Some(((20.0 * (peak / rms).log10()) * 100.0).round() / 100.0)
                } else {
                    None
                };
                let bitrate_kbps = if dur > 0.0 {
                    Some(((data.len() as f64 * 8.0 / dur / 1000.0) * 100.0).round() / 100.0)
                } else {
                    None
                };
                let per_channel: Vec<Value> = (0..ch)
                    .map(|ci| {
                        let c_rms = (ch_sq[ci] / frames.max(1) as f64).sqrt();
                        json!({
                            "channel": ci + 1,
                            "peak_dbfs": to_dbfs(ch_peaks[ci]),
                            "rms_dbfs": to_dbfs(c_rms),
                        })
                    })
                    .collect();
                let spec_cfg = SpectrumConfig {
                    fft_size: 2048,
                    spec_width: 64,
                    spec_height: 32,
                    log_scale: false,
                    dyn_range_db: 90.0,
                    colormap: "inferno",
                };
                let (_, _, dominant_hz) =
                    compute_spectrum_and_spectrogram(&mono, dec.sample_rate, &spec_cfg)?;
                let note_info = freq_to_note(dominant_hz)
                    .map(|(n, c, m)| json!({"note": n, "cents": c, "midi": m}));
                json!({
                    "codec": dec.codec,
                    "codec_raw": dec.codec_raw,
                    "container": dec.container,
                    "bits_per_sample": dec.bits_per_sample,
                    "sample_rate": dec.sample_rate,
                    "channels": dec.channels,
                    "frames": frames,
                    "duration": (dur * 10_000.0).round() / 10_000.0,
                    "bytes": data.len(),
                    "bitrate_kbps": bitrate_kbps,
                    "peak_amplitude": (peak * 10_000.0).round() / 10_000.0,
                    "peak_dbfs": to_dbfs(peak),
                    "rms_dbfs": to_dbfs(rms),
                    "crest_factor_db": crest_db,
                    "dc_offset": ((sum / n_samples) * 100_000.0).round() / 100_000.0,
                    "clipping_samples": clipping,
                    "silence_pct": ((silent as f64 / n_samples) * 10_000.0).round() / 100.0,
                    "dominant_hz": dominant_hz,
                    "dominant_note": note_info,
                    "per_channel": per_channel,
                    "tags": dec.tags,
                    "decode_errors": dec.decode_errors,
                })
            } else if slug == "audio-waveform-image" {
                let width = u64_or(input, "width", 1200).clamp(128, 4096) as u32;
                let height = u64_or(input, "height", 320).clamp(64, 2048) as u32;
                let style = str_field(input, &["style"]).unwrap_or("mirror");
                let fg = str_field(input, &["color", "foreground"]).unwrap_or("#2dd4bf");
                let bg = str_field(input, &["background"]).unwrap_or("#0b1220");
                let transparent = input
                    .get("transparent")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let bar_width = u64_or(input, "bar_width", 3).clamp(1, 32) as u32;
                let gap = u64_or(input, "gap", 1).clamp(0, 16) as u32;
                let show_rms = input.get("rms").and_then(Value::as_bool).unwrap_or(true);
                let wf_cfg = WaveformStyle {
                    width,
                    height,
                    style,
                    fg,
                    bg,
                    transparent,
                    bar_width,
                    gap,
                    show_rms,
                };
                let svg = render_waveform_svg(&mono, &wf_cfg);
                let png = svg_to_png(&svg, width, height)?;
                return Ok(ToolOutput {
                    result: json!({
                        "frames": frames,
                        "channels": dec.channels,
                        "sample_rate": dec.sample_rate,
                        "width": width,
                        "height": height,
                        "style": style,
                    }),
                    artifacts: vec![
                        Artifact::new("waveform.png", "image/png", png),
                        Artifact::new("waveform.svg", "image/svg+xml", svg.into_bytes()),
                    ],
                    warnings: vec![],
                });
            } else {
                // CRITICAL: artifacts[0] MUST be "image/svg+xml" (security_and_fixes.rs:804),
                // and artifacts[1] is the 2D STFT spectrogram PNG!
                let fft_size = u64_or(input, "fft_size", 2048).clamp(64, 8192) as usize;
                let width = u64_or(input, "width", 1200).clamp(128, 2048) as u32;
                let height = u64_or(input, "height", 512).clamp(64, 1024) as u32;
                let dyn_db = f64_or(input, "dynamic_range_db", 90.0).clamp(30.0, 140.0) as f32;
                let scale_mode = str_field(input, &["scale", "axis"]).unwrap_or("log");
                let log_scale = !scale_mode.eq_ignore_ascii_case("linear");
                let colormap = str_field(input, &["colormap", "palette"]).unwrap_or("inferno");

                let spec_cfg = SpectrumConfig {
                    fft_size,
                    spec_width: width,
                    spec_height: height,
                    log_scale,
                    dyn_range_db: dyn_db,
                    colormap,
                };
                let (svg, stft_png, peak_hz) =
                    compute_spectrum_and_spectrogram(&mono, dec.sample_rate, &spec_cfg)?;
                return Ok(ToolOutput {
                    result: json!({
                        "peak_hz": peak_hz,
                        "sample_rate": dec.sample_rate,
                        "channels": dec.channels,
                        "frames": frames,
                        "fft_size": fft_size.next_power_of_two(),
                        "scale": if log_scale { "log" } else { "linear" },
                        "dynamic_range_db": dyn_db,
                        "width": width,
                        "height": height,
                    }),
                    artifacts: vec![
                        Artifact::new("spectrum.svg", "image/svg+xml", svg.into_bytes()),
                        Artifact::new("spectrogram.png", "image/png", stft_png),
                    ],
                    warnings: vec![],
                });
            }
        }
        "binaural-beats" => {
            let carrier_opt = input.get("carrier").and_then(Value::as_f64);
            let beat_opt = input.get("beat").and_then(Value::as_f64);
            let (left, right) = if input.get("left").is_some() || input.get("right").is_some() {
                (f64_or(input, "left", 200.0), f64_or(input, "right", 204.0))
            } else if let Some(c) = carrier_opt {
                let b = beat_opt.unwrap_or(6.0);
                (c - b / 2.0, c + b / 2.0)
            } else {
                (200.0, 204.0)
            };
            let amp = f64_or(input, "amplitude", 0.25).clamp(0.01, 0.95);
            let n = (duration * f64::from(rate)).round().max(1.0) as usize;
            let mut samples = Vec::with_capacity(n * 2);
            for i in 0..n {
                let t = i as f64 / f64::from(rate);
                samples.push((amp * (std::f64::consts::TAU * left * t).sin()) as f32);
                samples.push((amp * (std::f64::consts::TAU * right * t).sin()) as f32);
            }
            apply_fade(&mut samples, 2, rate, 0.008, 0.008);
            let beat_hz = ((right - left).abs() * 100.0).round() / 100.0;
            let band = if beat_hz < 4.0 {
                "Delta"
            } else if beat_hz < 8.0 {
                "Theta"
            } else if beat_hz < 14.0 {
                "Alpha"
            } else if beat_hz < 30.0 {
                "Beta"
            } else {
                "Gamma"
            };
            return Ok(ToolOutput {
                result: json!({
                    "left": left,
                    "right": right,
                    "beat_hz": beat_hz,
                    "band": band,
                    "duration": duration,
                    "sample_rate": rate,
                }),
                artifacts: vec![Artifact::new(
                    "binaural.wav",
                    "audio/wav",
                    wav_bytes(&samples, rate, 2)?,
                )],
                warnings: vec![
                    "Use headphones; avoid continuous listening for extended periods.".to_owned(),
                ],
            });
        }
        "dtmf-tone-generator" => {
            let digits = str_field(input, &["digits", "text"]).unwrap_or("123");
            let tone_ms = f64_or(input, "tone_ms", 120.0).clamp(10.0, 2000.0);
            let gap_ms = f64_or(input, "gap_ms", 60.0).clamp(0.0, 2000.0);
            let pause_ms = f64_or(input, "pause_ms", gap_ms.max(200.0)).clamp(10.0, 4000.0);
            let amp = f64_or(input, "amplitude", 0.25).clamp(0.01, 0.45);
            let pairs = [
                ('1', 697.0, 1209.0),
                ('2', 697.0, 1336.0),
                ('3', 697.0, 1477.0),
                ('A', 697.0, 1633.0),
                ('4', 770.0, 1209.0),
                ('5', 770.0, 1336.0),
                ('6', 770.0, 1477.0),
                ('B', 770.0, 1633.0),
                ('7', 852.0, 1209.0),
                ('8', 852.0, 1336.0),
                ('9', 852.0, 1477.0),
                ('C', 852.0, 1633.0),
                ('*', 941.0, 1209.0),
                ('0', 941.0, 1336.0),
                ('#', 941.0, 1477.0),
                ('D', 941.0, 1633.0),
            ];
            let mut samples = Vec::new();
            let mut valid_chars = String::new();
            for raw_ch in digits.chars().take(128) {
                let d = raw_ch.to_ascii_uppercase();
                if let Some((_, lo, hi)) = pairs.iter().find(|(k, _, _)| *k == d) {
                    valid_chars.push(d);
                    let n = (tone_ms / 1000.0 * f64::from(rate)).round().max(1.0) as usize;
                    let mut seg = Vec::with_capacity(n);
                    for i in 0..n {
                        let t = i as f64 / f64::from(rate);
                        seg.push(
                            (amp * ((std::f64::consts::TAU * lo * t).sin()
                                + (std::f64::consts::TAU * hi * t).sin()))
                                as f32,
                        );
                    }
                    apply_fade(&mut seg, 1, rate, 0.004, 0.004);
                    samples.extend_from_slice(&seg);
                    samples.extend(std::iter::repeat_n(
                        0.0,
                        (gap_ms / 1000.0 * f64::from(rate)) as usize,
                    ));
                } else if matches!(d, ',' | ';' | ' ' | 'P') {
                    valid_chars.push(d);
                    samples.extend(std::iter::repeat_n(
                        0.0,
                        (pause_ms / 1000.0 * f64::from(rate)) as usize,
                    ));
                }
            }
            return Ok(ToolOutput {
                result: json!({
                    "digits": digits,
                    "encoded": valid_chars,
                    "tone_ms": tone_ms,
                    "gap_ms": gap_ms,
                    "sample_rate": rate,
                }),
                artifacts: vec![Artifact::new(
                    "dtmf.wav",
                    "audio/wav",
                    wav_bytes(&samples, rate, 1)?,
                )],
                warnings: vec![],
            });
        }
        "frequency-sweep" => {
            let nyq = (f64::from(rate) / 2.0 - 1.0).max(20.0);
            let log = bool_or(input, "logarithmic", true);
            let mut start = f64_or(input, "start", 20.0);
            let mut end = f64_or(input, "end", nyq.min(20000.0));
            if !start.is_finite() || !end.is_finite() || start < 0.0 || end < 0.0 {
                return Err(ToolError::field(
                    "start",
                    "sweep frequency must be positive",
                ));
            }
            if log {
                start = start.max(1.0);
                end = end.max(1.0);
            }
            let amp = f64_or(input, "amplitude", 0.25).clamp(0.01, 0.95);
            let n = (duration * f64::from(rate)).round().max(1.0) as usize;
            let mut samples = Vec::with_capacity(n);
            let mut phase = 0.0f64;
            for i in 0..n {
                let t = i as f64 / n as f64;
                let f = if log {
                    start * (end / start).powf(t)
                } else {
                    start + (end - start) * t
                };
                phase += std::f64::consts::TAU * f / f64::from(rate);
                samples.push((amp * phase.sin()) as f32);
            }
            apply_fade(&mut samples, 1, rate, 0.008, 0.008);
            return Ok(ToolOutput {
                result: json!({"start": start, "end": end, "log": log, "duration": duration, "sample_rate": rate}),
                artifacts: vec![Artifact::new(
                    "sweep.wav",
                    "audio/wav",
                    wav_bytes(&samples, rate, 1)?,
                )],
                warnings: vec![],
            });
        }
        "tone-generator" => {
            let nyq = (f64::from(rate) / 2.0 - 1.0).max(1.0);
            let raw_freq = f64_or(input, "frequency", 440.0);
            let mut warnings = Vec::new();
            let freq = if raw_freq > nyq {
                warnings.push(format!(
                    "Frequency {raw_freq} Hz exceeds Nyquist ({nyq:.0} Hz); clamped."
                ));
                nyq
            } else {
                raw_freq.max(1.0)
            };
            let amp = f64_or(input, "amplitude", 0.3).clamp(0.01, 0.95);
            let wf_raw = str_field(input, &["waveform", "wave", "shape", "type"]).unwrap_or("sine");
            let waveform = match wf_raw.trim().to_ascii_lowercase().as_str() {
                "square" => "square",
                "triangle" | "tri" => "triangle",
                "sawtooth" | "saw" => "sawtooth",
                _ => "sine",
            };
            let samples = tone_waveform(freq, duration, rate, amp, waveform);
            let note =
                freq_to_note(freq).map(|(n, c, m)| json!({"note": n, "cents": c, "midi": m}));
            return Ok(ToolOutput {
                result: json!({
                    "frequency": freq,
                    "waveform": waveform,
                    "duration": duration,
                    "sample_rate": rate,
                    "amplitude": amp,
                    "note": note,
                }),
                artifacts: vec![Artifact::new(
                    "tone.wav",
                    "audio/wav",
                    wav_bytes(&samples, rate, 1)?,
                )],
                warnings,
            });
        }
        "noise-generator" => {
            let amp = f64_or(input, "amplitude", 0.3).clamp(0.01, 0.95) as f32;
            let kind_raw =
                str_field(input, &["kind", "color", "noise_type", "type"]).unwrap_or("white");
            let kind = match kind_raw.trim().to_ascii_lowercase().as_str() {
                "pink" | "hong" => "pink",
                "brown" | "brownian" | "red" | "nau" => "brown",
                _ => "white",
            };
            let n = (duration * f64::from(rate)).round().max(1.0) as usize;
            let mut rng = rand::rng();
            let mut samples = Vec::with_capacity(n);

            match kind {
                "pink" => {
                    // Voss-McCartney 16-row pink noise generator, peak-normalized.
                    let mut rows = [0.0f32; 16];
                    for r in &mut rows {
                        *r = rng.random::<f32>() * 2.0 - 1.0;
                    }
                    let mut running_sum: f32 = rows.iter().sum();
                    let mut raw = Vec::with_capacity(n);
                    let mut peak = 1e-6f32;
                    for idx in 0..n {
                        let zeros = (idx + 1).trailing_zeros().min(15) as usize;
                        running_sum -= rows[zeros];
                        let nv = rng.random::<f32>() * 2.0 - 1.0;
                        rows[zeros] = nv;
                        running_sum += nv;
                        let white = rng.random::<f32>() * 2.0 - 1.0;
                        let v = (running_sum + white) / 17.0;
                        peak = peak.max(v.abs());
                        raw.push(v);
                    }
                    let scale = amp / peak;
                    samples.extend(raw.into_iter().map(|v| v * scale));
                }
                "brown" => {
                    // Leaky integrator Brownian noise with DC removal & peak normalization.
                    let mut acc = 0.0f32;
                    let mut raw = Vec::with_capacity(n);
                    let mut mean = 0.0f64;
                    for _ in 0..n {
                        let white = rng.random::<f32>() * 2.0 - 1.0;
                        acc = acc * 0.996 + white * 0.04;
                        raw.push(acc);
                        mean += f64::from(acc);
                    }
                    let avg = (mean / n.max(1) as f64) as f32;
                    let mut peak = 1e-6f32;
                    for v in &mut raw {
                        *v -= avg;
                        peak = peak.max(v.abs());
                    }
                    let scale = amp / peak;
                    samples.extend(raw.into_iter().map(|v| v * scale));
                }
                _ => {
                    for _ in 0..n {
                        samples.push((rng.random::<f32>() * 2.0 - 1.0) * amp);
                    }
                }
            }
            apply_fade(&mut samples, 1, rate, 0.005, 0.005);
            return Ok(ToolOutput {
                result: json!({
                    "kind": kind,
                    "duration": duration,
                    "sample_rate": rate,
                    "amplitude": amp,
                }),
                artifacts: vec![Artifact::new(
                    format!("noise-{kind}.wav"),
                    "audio/wav",
                    wav_bytes(&samples, rate, 1)?,
                )],
                warnings: vec![],
            });
        }
        "metronome" => {
            let bpm = f64_or(input, "bpm", 120.0).clamp(20.0, 300.0);
            let meter_str = str_field(input, &["meter", "time_signature"]).unwrap_or("4/4");
            let meter_beats = meter_str
                .split('/')
                .next()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .filter(|&v| (1..=16).contains(&v))
                .unwrap_or(4);
            let beats_per_bar = u64_or(input, "beats_per_bar", meter_beats).clamp(1, 16) as usize;
            let beats = if let Some(bars) = input.get("bars").and_then(Value::as_u64) {
                (bars.clamp(1, 64) * beats_per_bar as u64).min(256)
            } else {
                u64_or(input, "beats", 8).clamp(1, 256)
            };
            let subdivision = u64_or(input, "subdivision", 1).clamp(1, 4) as usize;
            let accent = input.get("accent").and_then(Value::as_bool).unwrap_or(true);
            let timbre = str_field(input, &["timbre", "sound"]).unwrap_or("wood");

            let beat_secs = 60.0 / bpm;
            let sub_secs = beat_secs / subdivision as f64;
            let total_events = (beats as usize) * subdivision;
            let total_samples = ((beats as f64 * beat_secs + 0.05) * f64::from(rate)) as usize;
            let mut samples = vec![0.0f32; total_samples];

            let synth_click = |freq: f64, gain: f64| -> Vec<f32> {
                let len = (0.04 * f64::from(rate)) as usize;
                (0..len)
                    .map(|i| {
                        let t = i as f64 / f64::from(rate);
                        let env = match timbre {
                            "beep" => (1.0 - i as f64 / len.max(1) as f64).powf(0.5),
                            "click" => (-t * 140.0).exp(),
                            _ => (-t * 85.0).exp(),
                        };
                        let sig = if timbre == "wood" {
                            (std::f64::consts::TAU * freq * t).sin()
                                + 0.35 * (std::f64::consts::TAU * freq * 1.5 * t).sin()
                        } else {
                            (std::f64::consts::TAU * freq * t).sin()
                        };
                        (gain * env * sig) as f32
                    })
                    .collect()
            };

            for ev in 0..total_events {
                let start = (ev as f64 * sub_secs * f64::from(rate)).round() as usize;
                let is_main_beat = ev.is_multiple_of(subdivision);
                let beat_idx = ev / subdivision;
                let is_downbeat = is_main_beat && accent && beat_idx.is_multiple_of(beats_per_bar);
                let (freq, gain) = if is_downbeat {
                    (1760.0, 0.70)
                } else if is_main_beat {
                    (1174.66, 0.45)
                } else {
                    (880.0, 0.22)
                };
                let click = synth_click(freq, gain);
                for (i, s) in click.into_iter().enumerate() {
                    if start + i < samples.len() {
                        samples[start + i] = (samples[start + i] + s).clamp(-1.0, 1.0);
                    }
                }
            }
            return Ok(ToolOutput {
                result: json!({
                    "bpm": bpm,
                    "beats": beats,
                    "meter": meter_str,
                    "beats_per_bar": beats_per_bar,
                    "subdivision": subdivision,
                    "timbre": timbre,
                    "sample_rate": rate,
                }),
                artifacts: vec![Artifact::new(
                    "metronome.wav",
                    "audio/wav",
                    wav_bytes(&samples, rate, 1)?,
                )],
                warnings: vec![],
            });
        }
        "voice-recorder" => {
            match bytes(input, opts) {
                Ok(data) => {
                    let dec = decode_audio(&data, str_field(input, &["filename", "name"]))?;
                    let mut ch = dec.channels.max(1);
                    let mut sr = dec.sample_rate.max(1);
                    let mut samples = dec.samples;

                    // Explicit mono mixdown only when requested.
                    if input.get("mono").and_then(Value::as_bool).unwrap_or(false) && ch > 1 {
                        samples = to_mono(&samples, ch);
                        ch = 1;
                    }

                    // Trim in seconds per channel frame.
                    let ch_usize = ch as usize;
                    let total_frames = samples.len() / ch_usize;
                    let start_sec = f64_or(input, "trim_start", 0.0).max(0.0);
                    let end_sec = input.get("trim_end").and_then(Value::as_f64);
                    let start_frame =
                        ((start_sec * f64::from(sr)).round() as usize).min(total_frames);
                    let end_frame = end_sec
                        .map(|e| {
                            ((e.max(start_sec) * f64::from(sr)).round() as usize).min(total_frames)
                        })
                        .unwrap_or(total_frames);
                    if start_frame > 0 || end_frame < total_frames {
                        samples = samples[start_frame * ch_usize..end_frame * ch_usize].to_vec();
                    }

                    // Reverse per frame (preserving channel order L/R).
                    if input
                        .get("reverse")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                        && !samples.is_empty()
                    {
                        let mut rev = Vec::with_capacity(samples.len());
                        for frame in samples.chunks_exact(ch_usize).rev() {
                            rev.extend_from_slice(frame);
                        }
                        samples = rev;
                    }

                    // Resample if target_sample_rate is specified.
                    if let Some(target_sr) = input
                        .get("target_sample_rate")
                        .and_then(Value::as_u64)
                        .map(|v| v.clamp(8000, 192_000) as u32)
                    {
                        if target_sr != sr {
                            samples = linear_resample(&samples, ch, sr, target_sr);
                            sr = target_sr;
                        }
                    }

                    // Gain / volume & peak normalization.
                    let gain = if let Some(db) = input.get("gain_db").and_then(Value::as_f64) {
                        10f64.powf(db / 20.0) as f32
                    } else {
                        f64_or(input, "volume", 1.0).clamp(0.0, 10.0) as f32
                    };
                    if (gain - 1.0).abs() > 1e-4 {
                        for s in &mut samples {
                            *s *= gain;
                        }
                    }
                    if input
                        .get("normalize")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                    {
                        let peak = samples.iter().fold(0.0f32, |a, b| a.max(b.abs()));
                        if peak > 1e-6 {
                            let target = 0.891_25 / peak; // -1 dBFS
                            for s in &mut samples {
                                *s *= target;
                            }
                        }
                    }
                    let fade_in = f64_or(input, "fade_in", 0.0).clamp(0.0, 30.0);
                    let fade_out = f64_or(input, "fade_out", 0.0).clamp(0.0, 30.0);
                    if fade_in > 0.0 || fade_out > 0.0 {
                        apply_fade(&mut samples, ch, sr, fade_in, fade_out);
                    }

                    let out_frames = samples.len() / ch_usize;
                    let out_dur = out_frames as f64 / f64::from(sr);
                    return Ok(ToolOutput {
                        result: json!({
                            "from_buffer": true,
                            "codec": dec.codec,
                            "channels": ch,
                            "sample_rate": sr,
                            "frames": out_frames,
                            "duration": (out_dur * 10_000.0).round() / 10_000.0,
                            "decoded_samples": samples.len(),
                        }),
                        artifacts: vec![Artifact::new(
                            "recording.wav",
                            "audio/wav",
                            wav_bytes(&samples, sr, ch)?,
                        )],
                        warnings: vec![],
                    });
                }
                Err(e) if e.code == ErrorCode::NetworkDenied || e.code == ErrorCode::TooLarge => {
                    return Err(e);
                }
                Err(_) => {}
            }
            return Err(ToolError::new(
                ErrorCode::UnsupportedFormat,
                "direct microphone access is unavailable in headless mode; pass a recorded audio buffer",
            )
            .hint("Provide recorded audio via `file_base64` or `path`."));
        }
        "webcam-recorder" | "screen-recorder" => {
            let frames = input
                .get("frames")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if frames.is_empty() {
                // Check if caller passed a pre-recorded video buffer via file_base64/path.
                match bytes(input, opts) {
                    Ok(vbytes) if looks_like_video_container(&vbytes) => {
                        let meta = parse_video_metadata(&vbytes);
                        return Ok(ToolOutput {
                            result: json!({
                                "from_buffer": true,
                                "container": meta.container,
                                "duration": meta.duration_secs,
                                "width": meta.width,
                                "height": meta.height,
                                "video_codec": meta.video_codec,
                                "audio_codec": meta.audio_codec,
                                "bytes": vbytes.len(),
                            }),
                            artifacts: vec![Artifact::new("capture.mp4", "video/mp4", vbytes)],
                            warnings: vec![],
                        });
                    }
                    Err(e)
                        if e.code == ErrorCode::NetworkDenied || e.code == ErrorCode::TooLarge =>
                    {
                        return Err(e);
                    }
                    _ => {}
                }
                return Err(ToolError::new(
                    ErrorCode::UnsupportedFormat,
                    "direct camera/screen recording is unavailable in headless mode",
                )
                .hint("Provide a `frames` array (base64 PNG/JPEG) or a recorded video buffer."));
            }
            let delay = u64_or(input, "delay", 100).min(u16::MAX as u64) as u16;
            let first = ::image::load_from_memory(&bytes(&frames[0], opts)?)
                .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
            let (fw, fh) = (first.width(), first.height());
            if fw == 0 || fh == 0 || fw > 4096 || fh > 4096 {
                return Err(ToolError::new(
                    ErrorCode::TooLarge,
                    "frame dimensions exceed the 4096x4096 limit",
                ));
            }
            let frame_count = frames.len().min(120);
            let mut buf = Vec::new();
            {
                let mut enc = gif::Encoder::new(&mut buf, fw as u16, fh as u16, &[])
                    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                enc.set_repeat(gif::Repeat::Infinite)
                    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                for f in frames.into_iter().take(frame_count) {
                    let img = ::image::load_from_memory(&bytes(&f, opts)?)
                        .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                    let fitted = if img.width() == fw && img.height() == fh {
                        img.to_rgba8()
                    } else {
                        img.resize_exact(fw, fh, ::image::imageops::FilterType::Lanczos3)
                            .to_rgba8()
                    };
                    let mut frame = gif::Frame::from_rgba_speed(
                        fw as u16,
                        fh as u16,
                        &mut fitted.into_raw(),
                        10,
                    );
                    frame.delay = delay;
                    enc.write_frame(&frame)
                        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                }
            }
            return Ok(ToolOutput {
                result: json!({"frames": frame_count, "width": fw, "height": fh}),
                artifacts: vec![Artifact::new("capture.gif", "image/gif", buf)],
                warnings: vec![],
            });
        }
        "extract-video-frames" | "video-thumbnail" => {
            let frames_arr = input
                .get("frames")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();

            // Path 1: Video bytes supplied (`file_base64`, `data_uri`, `path`, `video`).
            let video_bytes_opt = if frames_arr.is_empty() {
                match bytes(input, opts) {
                    Ok(b) => Some(b),
                    Err(e)
                        if e.code == ErrorCode::NetworkDenied || e.code == ErrorCode::TooLarge =>
                    {
                        return Err(e);
                    }
                    Err(_) => None,
                }
            } else {
                None
            };

            if let Some(vbytes) = video_bytes_opt {
                if !looks_like_video_container(&vbytes) {
                    return Err(ToolError::new(
                        ErrorCode::UnsupportedCodec,
                        "input is not a supported video container (MP4/MOV/WebM/MKV/AVI)",
                    ));
                }
                let meta = parse_video_metadata(&vbytes);
                let out_fmt = str_field(input, &["format"]).unwrap_or("png");
                let quality = u64_or(input, "quality", 85).clamp(1, 100) as u8;
                let scale_w = input
                    .get("width")
                    .and_then(Value::as_u64)
                    .map(|v| v.clamp(16, 4096) as u32);
                let scale_h = input
                    .get("height")
                    .and_then(Value::as_u64)
                    .map(|v| v.clamp(16, 4096) as u32);

                if slug == "video-thumbnail" {
                    let mode = str_field(input, &["mode"]).unwrap_or("grid");
                    let wants_single = mode == "single"
                        || (input.get("timestamp").is_some()
                            && input.get("cols").is_none()
                            && input.get("rows").is_none());
                    if wants_single {
                        let ts = f64_or(
                            input,
                            "timestamp",
                            meta.duration_secs.map_or(0.0, |d| d * 0.5),
                        );
                        let extracted = extract_video_frames_ffmpeg(
                            &vbytes,
                            &meta,
                            &FrameExtractConfig {
                                count: 1,
                                interval_secs: None,
                                fps: None,
                                start_secs: ts,
                                duration_limit: None,
                                scale_w,
                                scale_h,
                                out_fmt: "png",
                            },
                        )?;
                        let img = ::image::load_from_memory(&extracted[0].0)
                            .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                        let (enc_bytes, mime, ext) = encode_image_bytes(&img, out_fmt, quality)?;
                        return Ok(ToolOutput {
                            result: json!({
                                "mode": "single",
                                "timestamp": ts,
                                "width": img.width(),
                                "height": img.height(),
                                "container": meta.container,
                                "duration": meta.duration_secs,
                                "video_codec": meta.video_codec,
                            }),
                            artifacts: vec![Artifact::new(
                                format!("thumbnail.{ext}"),
                                mime,
                                enc_bytes,
                            )],
                            warnings: vec![],
                        });
                    }

                    let cols = u64_or(input, "cols", 3).clamp(1, 8) as u32;
                    let rows = u64_or(input, "rows", 3).clamp(1, 8) as u32;
                    let cell_w = u64_or(input, "cell_width", 320).clamp(64, 1024) as u32;
                    let cell_h = u64_or(input, "cell_height", 180).clamp(48, 1024) as u32;
                    let target = (cols * rows) as usize;
                    let extracted = extract_video_frames_ffmpeg(
                        &vbytes,
                        &meta,
                        &FrameExtractConfig {
                            count: target,
                            interval_secs: None,
                            fps: None,
                            start_secs: 0.0,
                            duration_limit: None,
                            scale_w: Some(cell_w),
                            scale_h: None,
                            out_fmt: "png",
                        },
                    )?;
                    let mut decoded_frames = Vec::with_capacity(extracted.len());
                    for (fb, ts) in extracted {
                        let img = ::image::load_from_memory(&fb)
                            .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                        decoded_frames.push((img, Some(ts)));
                    }
                    let header = format!(
                        "{} | {}x{} | {}",
                        meta.container,
                        meta.width.unwrap_or(0),
                        meta.height.unwrap_or(0),
                        meta.duration_secs
                            .map_or_else(|| "unknown".to_owned(), |d| format!("{d:.1}s"))
                    );
                    let sheet =
                        render_contact_sheet(&decoded_frames, cols, rows, cell_w, cell_h, &header);
                    let (enc_bytes, mime, ext) = encode_image_bytes(&sheet, out_fmt, quality)?;
                    return Ok(ToolOutput {
                        result: json!({
                            "mode": "grid",
                            "cols": cols,
                            "rows": rows,
                            "frames": decoded_frames.len(),
                            "width": sheet.width(),
                            "height": sheet.height(),
                            "container": meta.container,
                            "duration": meta.duration_secs,
                            "video_codec": meta.video_codec,
                            "audio_codec": meta.audio_codec,
                        }),
                        artifacts: vec![Artifact::new(
                            format!("thumbnail-grid.{ext}"),
                            mime,
                            enc_bytes,
                        )],
                        warnings: vec![],
                    });
                }

                // extract-video-frames from video bytes via bounded ffmpeg.
                let count = u64_or(input, "count", 12).clamp(1, 100) as usize;
                let interval = input
                    .get("interval")
                    .or_else(|| input.get("interval_secs"))
                    .and_then(Value::as_f64);
                let fps = input.get("fps").and_then(Value::as_f64);
                let start_s = f64_or(input, "start", 0.0).max(0.0);
                let dur_lim = input
                    .get("end")
                    .and_then(Value::as_f64)
                    .map(|e| (e - start_s).max(0.1));
                let extracted = extract_video_frames_ffmpeg(
                    &vbytes,
                    &meta,
                    &FrameExtractConfig {
                        count,
                        interval_secs: interval,
                        fps,
                        start_secs: start_s,
                        duration_limit: dur_lim,
                        scale_w,
                        scale_h,
                        out_fmt,
                    },
                )?;
                let mut artifacts = Vec::with_capacity(extracted.len());
                for (i, (fb, _)) in extracted.into_iter().enumerate() {
                    let (enc_bytes, mime, ext) = if out_fmt.eq_ignore_ascii_case("webp") {
                        let img = ::image::load_from_memory(&fb)
                            .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                        encode_image_bytes(&img, "webp", quality)?
                    } else if out_fmt.eq_ignore_ascii_case("jpg")
                        || out_fmt.eq_ignore_ascii_case("jpeg")
                    {
                        (fb, "image/jpeg", "jpg")
                    } else {
                        (fb, "image/png", "png")
                    };
                    artifacts.push(Artifact::new(
                        format!("frame-{i:03}.{ext}"),
                        mime,
                        enc_bytes,
                    ));
                }
                return Ok(ToolOutput {
                    result: json!({
                        "frames": artifacts.len(),
                        "container": meta.container,
                        "duration": meta.duration_secs,
                        "width": meta.width,
                        "height": meta.height,
                        "video_codec": meta.video_codec,
                        "audio_codec": meta.audio_codec,
                    }),
                    artifacts,
                    warnings: vec![],
                });
            }

            if frames_arr.is_empty() {
                return Err(ToolError::new(
                    ErrorCode::UnsupportedCodec,
                    "provide a video file (MP4/WebM/MKV/MOV) or a `frames` array",
                )
                .hint("Pass video via `file_base64`/`path` or provide `frames`."));
            }

            if slug == "video-thumbnail" {
                let want_grid = str_field(input, &["mode"])
                    .is_some_and(|m| m == "grid" || m == "contact_sheet")
                    || input.get("cols").is_some()
                    || input.get("rows").is_some()
                    || input.get("grid").and_then(Value::as_bool).unwrap_or(false);
                if want_grid {
                    let cols = u64_or(input, "cols", 2).clamp(1, 8) as u32;
                    let rows = u64_or(
                        input,
                        "rows",
                        u64::from(((frames_arr.len() as u32).div_ceil(cols)).max(1)),
                    )
                    .clamp(1, 8) as u32;
                    let cell_w = u64_or(input, "cell_width", 320).clamp(32, 1024) as u32;
                    let cell_h = u64_or(input, "cell_height", 180).clamp(32, 1024) as u32;
                    let mut decoded = Vec::new();
                    for (i, f) in frames_arr.iter().take((cols * rows) as usize).enumerate() {
                        let img = ::image::load_from_memory(&bytes(f, opts)?)
                            .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                        decoded.push((img, Some(i as f64)));
                    }
                    let sheet = render_contact_sheet(
                        &decoded,
                        cols,
                        rows,
                        cell_w,
                        cell_h,
                        &format!("Contact Sheet ({} frames)", decoded.len()),
                    );
                    let out_fmt = str_field(input, &["format"]).unwrap_or("png");
                    let quality = u64_or(input, "quality", 85).clamp(1, 100) as u8;
                    let (enc_bytes, mime, ext) = encode_image_bytes(&sheet, out_fmt, quality)?;
                    return Ok(ToolOutput {
                        result: json!({"mode": "grid", "cols": cols, "rows": rows, "frames": decoded.len(), "width": sheet.width(), "height": sheet.height()}),
                        artifacts: vec![Artifact::new(
                            format!("thumbnail-grid.{ext}"),
                            mime,
                            enc_bytes,
                        )],
                        warnings: vec![],
                    });
                }

                let idx = (u64_or(input, "index", (frames_arr.len() / 2) as u64) as usize)
                    .min(frames_arr.len() - 1);
                let data = bytes(&frames_arr[idx], opts)?;
                let img = ::image::load_from_memory(&data)
                    .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                let thumb = if let (Some(w), Some(h)) = (
                    input.get("width").and_then(Value::as_u64),
                    input.get("height").and_then(Value::as_u64),
                ) {
                    crate::image::fit_cover_public(
                        &img,
                        w.clamp(16, 4096) as u32,
                        h.clamp(16, 4096) as u32,
                    )
                } else {
                    img
                };
                let out_fmt = str_field(input, &["format"]).unwrap_or("png");
                let quality = u64_or(input, "quality", 85).clamp(1, 100) as u8;
                let (buf, mime, ext) = encode_image_bytes(&thumb, out_fmt, quality)?;
                return Ok(ToolOutput {
                    result: json!({"index": idx, "width": thumb.width(), "height": thumb.height()}),
                    artifacts: vec![Artifact::new(format!("thumbnail.{ext}"), mime, buf)],
                    warnings: vec![],
                });
            }

            let mut artifacts = Vec::new();
            for (i, f) in frames_arr.iter().take(100).enumerate() {
                let data = bytes(f, opts)?;
                let ext = if data.starts_with(&[0xFF, 0xD8]) {
                    "jpg"
                } else {
                    "png"
                };
                let mime = if ext == "jpg" {
                    "image/jpeg"
                } else {
                    "image/png"
                };
                artifacts.push(Artifact::new(format!("frame-{i:03}.{ext}"), mime, data));
            }
            return Ok(ToolOutput {
                result: json!({"frames": artifacts.len()}),
                artifacts,
                warnings: vec![],
            });
        }
        _ => {
            return Err(ToolError::new(
                ErrorCode::NotFound,
                format!("media handler does not support `{slug}`"),
            ))
        }
    };
    Ok(ToolOutput::json(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo_440hz_wav(secs: f64, rate: u32) -> Vec<u8> {
        let n = (secs * f64::from(rate)).round() as usize;
        let mut samples = Vec::with_capacity(n * 2);
        for i in 0..n {
            let s =
                (0.5 * (std::f64::consts::TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32;
            samples.push(s);
            samples.push(s);
        }
        wav_bytes(&samples, rate, 2).expect("wav")
    }

    #[test]
    fn audio_info_and_stft_stereo_440hz() {
        let opts = ExecuteOptions::default();
        let wav = stereo_440hz_wav(1.0, 44100);
        let wav_b64 = b64(&wav);

        let info = run("audio-info", &json!({"file_base64": wav_b64}), &opts).expect("info");
        assert_eq!(info.result["codec"], "PCM 16-bit");
        assert_eq!(info.result["channels"], 2);
        assert_eq!(info.result["sample_rate"], 44100);
        assert!(info.result["peak_dbfs"].is_number());
        assert!(info.result["rms_dbfs"].is_number());
        let dom = info.result["dominant_hz"].as_f64().unwrap();
        assert!((dom - 440.0).abs() < 2.0, "dominant_hz={dom}");

        let spec = run(
            "audio-spectrogram",
            &json!({"file_base64": wav_b64, "width": 256, "height": 128}),
            &opts,
        )
        .expect("spec");
        let peak = spec.result["peak_hz"].as_f64().unwrap();
        assert!((peak - 440.0).abs() < 2.0, "stereo peak_hz={peak}");
        assert_eq!(spec.artifacts.len(), 2);
        assert_eq!(spec.artifacts[0].mime, "image/svg+xml");
        assert_eq!(spec.artifacts[1].mime, "image/png");
        assert!(spec.artifacts[1]
            .bytes
            .starts_with(&[0x89, b'P', b'N', b'G']));

        let wf = run(
            "audio-waveform-image",
            &json!({"file_base64": wav_b64, "width": 320, "height": 120, "style": "bars", "color": "#38bdf8"}),
            &opts,
        )
        .expect("waveform");
        assert_eq!(wf.artifacts[0].mime, "image/png");
        assert_eq!(wf.artifacts[1].mime, "image/svg+xml");
    }

    #[test]
    fn generators_noise_tone_dtmf_metronome_and_buffer() {
        let opts = ExecuteOptions::default();

        for kind in ["white", "pink", "brown"] {
            let n = run(
                "noise-generator",
                &json!({"kind": kind, "duration": 0.2}),
                &opts,
            )
            .expect(kind);
            assert_eq!(n.result["kind"], kind);
            assert!(n.result.get("frequency").is_none());
            assert_eq!(n.artifacts[0].filename, format!("noise-{kind}.wav"));
        }

        for wf in ["sine", "square", "triangle", "sawtooth"] {
            let t = run(
                "tone-generator",
                &json!({"waveform": wf, "frequency": 440.0, "duration": 0.1}),
                &opts,
            )
            .expect(wf);
            assert_eq!(t.result["waveform"], wf);
            assert_eq!(t.result["note"]["note"], "A4");
        }

        let dtmf = run(
            "dtmf-tone-generator",
            &json!({"digits": "123A*#,D", "tone_ms": 40, "gap_ms": 20}),
            &opts,
        )
        .expect("dtmf");
        assert_eq!(dtmf.result["encoded"], "123A*#,D");

        let met = run(
            "metronome",
            &json!({"bpm": 120, "meter": "3/4", "bars": 2, "subdivision": 2}),
            &opts,
        )
        .expect("met");
        assert_eq!(met.result["beats_per_bar"], 3);
        assert_eq!(met.result["beats"], 6);

        // Empty recording returns honest UnsupportedFormat
        assert_eq!(
            run("voice-recorder", &json!({}), &opts)
                .expect_err("empty")
                .code,
            ErrorCode::UnsupportedFormat
        );

        // Stereo WAV buffer preserves 2 channels & 1.0s duration (no half-speed mono bug!)
        let stereo = stereo_440hz_wav(1.0, 22050);
        let rec = run(
            "voice-recorder",
            &json!({"file_base64": b64(&stereo), "normalize": true}),
            &opts,
        )
        .expect("buffer");
        assert_eq!(rec.result["channels"], 2);
        let dur = rec.result["duration"].as_f64().unwrap();
        assert!((dur - 1.0).abs() < 0.02, "dur={dur}");
        let rdr = hound::WavReader::new(Cursor::new(&rec.artifacts[0].bytes)).expect("wav");
        assert_eq!(rdr.spec().channels, 2);
    }

    #[test]
    fn video_metadata_and_frames_contact_sheet() {
        let opts = ExecuteOptions::default();

        // Hardware capture without buffer returns UnsupportedFormat
        assert_eq!(
            run("webcam-recorder", &json!({}), &opts)
                .expect_err("webcam")
                .code,
            ErrorCode::UnsupportedFormat
        );
        assert_eq!(
            run("screen-recorder", &json!({}), &opts)
                .expect_err("screen")
                .code,
            ErrorCode::UnsupportedFormat
        );

        // Contact sheet from frames array
        let mut png_bytes = Vec::new();
        DynamicImage::new_rgba8(16, 16)
            .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
            .unwrap();
        let pb64 = b64(&png_bytes);
        let grid = run(
            "video-thumbnail",
            &json!({"frames": [pb64, pb64, pb64, pb64], "cols": 2, "rows": 2, "cell_width": 64, "cell_height": 48}),
            &opts,
        )
        .expect("grid");
        assert_eq!(grid.result["mode"], "grid");
        assert_eq!(grid.artifacts[0].mime, "image/png");
        let grid_img = image::load_from_memory(&grid.artifacts[0].bytes).unwrap();
        assert!(grid_img.width() >= 128);

        // If ffmpeg is installed on host, test real MP4 extraction & contact sheet
        if Command::new("ffmpeg")
            .arg("-version")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            let dir = TempDirGuard::new("omni-utility-vid-test").unwrap();
            let mp4 = dir.path.join("sample.mp4");
            let mp4_s = mp4.to_string_lossy().into_owned();
            if run_ffmpeg_bounded(
                &[
                    "-y",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=c=teal:s=64x48:d=1.0",
                    "-pix_fmt",
                    "yuv420p",
                    &mp4_s,
                ],
                &dir.path,
            )
            .is_ok()
            {
                let vbytes = std::fs::read(&mp4).unwrap();
                let meta = parse_video_metadata(&vbytes);
                assert_eq!(meta.width, Some(64));
                assert_eq!(meta.height, Some(48));

                let vb64 = b64(&vbytes);
                let ext = run(
                    "extract-video-frames",
                    &json!({"file_base64": vb64, "count": 3}),
                    &opts,
                )
                .expect("extract mp4");
                assert_eq!(ext.artifacts.len(), 3);
                assert_eq!(ext.artifacts[0].mime, "image/png");

                let sheet = run(
                    "video-thumbnail",
                    &json!({"file_base64": vb64, "cols": 2, "rows": 2, "cell_width": 64, "cell_height": 48}),
                    &opts,
                )
                .expect("mp4 contact sheet");
                assert_eq!(sheet.result["mode"], "grid");
                assert_eq!(sheet.artifacts[0].mime, "image/png");
            }
        }
    }
}
