//! Shared image decoding, encoding, color, SVG, font, and archive helpers.

use crate::common::*;
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::{
    DynamicImage, ExtendedColorType, GenericImageView, ImageEncoder as _, ImageFormat, Rgba,
    RgbaImage,
};
use omni_utility_core::{
    sanitize_filename, Artifact, ErrorCode, ExecuteOptions, Result, ToolError,
};
use serde_json::Value;
use std::collections::HashSet;
use std::io::{Cursor, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

pub const MAX_IMG_DIM: u64 = 8192;
pub const MAX_PIXEL_COUNT: u64 = 64_000_000;
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(1);

pub static NOTO_FONT: LazyLock<Option<FontRef<'static>>> =
    LazyLock::new(|| FontRef::try_from_slice(NOTO_SANS_TTF).ok());

pub static MONO_FONT: LazyLock<Option<FontRef<'static>>> =
    LazyLock::new(|| FontRef::try_from_slice(MONO_TTF).ok());

struct TempFileGuard(std::path::PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// True when `data` begins with an ISO BMFF `ftyp` box declaring AVIF/AVIS.
pub fn looks_like_avif(data: &[u8]) -> bool {
    if data.len() < 12 || &data[4..8] != b"ftyp" {
        return false;
    }
    let box_end = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let end = box_end.clamp(12, data.len().min(64));
    let major = &data[8..12];
    if major == b"avif" || major == b"avis" {
        return true;
    }
    data[12..end]
        .as_chunks::<4>()
        .0
        .iter()
        .any(|brand| brand == b"avif" || brand == b"avis")
}

/// True when `data` starts with `<svg` or `<?xml` followed by `<svg`.
pub fn looks_like_svg(data: &[u8]) -> bool {
    let s = String::from_utf8_lossy(&data[..data.len().min(512)]);
    let t = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    t.starts_with("<svg") || (t.starts_with("<?xml") && t.contains("<svg"))
}

fn wait_child_bounded(
    child: &mut std::process::Child,
    timeout: Duration,
) -> std::io::Result<std::process::ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "AVIF decoder timed out",
            ));
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn decode_avif_via_external(data: &[u8]) -> Option<DynamicImage> {
    let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let in_name = format!("omni-utility-avif-{pid}-{id}.avif");
    let out_name = format!("omni-utility-avif-{pid}-{id}.png");
    let temp_in = std::env::temp_dir().join(&in_name);
    let (base_dir, in_path) = if std::fs::write(&temp_in, data).is_ok() {
        (std::env::temp_dir(), temp_in)
    } else {
        let cwd = std::env::current_dir().ok()?;
        let cwd_in = cwd.join(&in_name);
        std::fs::write(&cwd_in, data).ok()?;
        (cwd, cwd_in)
    };
    let _guard = TempFileGuard(in_path.clone());
    let out_path = base_dir.join(&out_name);
    let _out_guard = TempFileGuard(out_path.clone());

    // On macOS, prefer Apple's built-in `/usr/bin/sips` (ImageIO AVIF decoder), which works
    // inside macOS Seatbelt without linking Homebrew `libdav1d`.
    #[cfg(target_os = "macos")]
    if let Ok(mut child) = Command::new("/usr/bin/sips")
        .args(["-s", "format", "png"])
        .arg(&in_path)
        .arg("--out")
        .arg(&out_path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Ok(status) = wait_child_bounded(&mut child, Duration::from_secs(12)) {
            if status.success() {
                if let Ok(bytes) = std::fs::read(&out_path) {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        return Some(img);
                    }
                }
            }
        }
    }

    // Try ffmpeg next (handles full ISOBMFF AVIF container -> PNG stdout).
    if let Ok(mut child) = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-i"])
        .arg(&in_path)
        .args([
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Ok(status) = wait_child_bounded(&mut child, Duration::from_secs(12)) {
            if status.success() {
                if let Some(mut stdout) = child.stdout.take() {
                    let mut buf = Vec::new();
                    if std::io::Read::read_to_end(&mut stdout, &mut buf).is_ok() {
                        if let Ok(img) = image::load_from_memory(&buf) {
                            return Some(img);
                        }
                    }
                }
            }
        }
    }

    // Fallback to dav1d CLI if bitstream is raw OBU/IVF.
    if let Ok(mut child) = Command::new("dav1d")
        .arg("-i")
        .arg(&in_path)
        .arg("-o")
        .arg(&out_path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Ok(status) = wait_child_bounded(&mut child, Duration::from_secs(12)) {
            if status.success() {
                if let Ok(bytes) = std::fs::read(&out_path) {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        return Some(img);
                    }
                }
            }
        }
    }
    None
}

/// Load a raster image (including native AVIF via `dav1d`, bounded AVIF CLI fallback, or SVG).
pub fn load(input: &Value, opts: &ExecuteOptions) -> Result<DynamicImage> {
    let data = bytes(input, opts)?;
    load_from_bytes(&data)
}

/// Decode raw image bytes into a bounded [`DynamicImage`].
pub fn load_from_bytes(data: &[u8]) -> Result<DynamicImage> {
    let img = match image::load_from_memory(data) {
        Ok(im) => im,
        Err(orig_err) => {
            if looks_like_avif(data) {
                if let Some(im) = decode_avif_via_external(data) {
                    im
                } else {
                    return Err(ToolError::new(
                        ErrorCode::DecodeError,
                        format!("không giải mã được ảnh AVIF: {orig_err}"),
                    ));
                }
            } else if looks_like_svg(data) {
                let text = std::str::from_utf8(data).map_err(|e| {
                    ToolError::new(ErrorCode::DecodeError, format!("SVG không hợp lệ: {e}"))
                })?;
                DynamicImage::ImageRgba8(render_svg_str(text, None, None, None)?)
            } else {
                return Err(ToolError::new(
                    ErrorCode::DecodeError,
                    format!("ảnh không hợp lệ: {orig_err}"),
                ));
            }
        }
    };
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "ảnh có kích thước bằng 0",
        ));
    }
    if u64::from(w) > MAX_IMG_DIM * 2
        || u64::from(h) > MAX_IMG_DIM * 2
        || u64::from(w) * u64::from(h) > MAX_PIXEL_COUNT
    {
        return Err(ToolError::new(
            ErrorCode::TooLarge,
            "kích thước ảnh vượt quá giới hạn an toàn",
        ));
    }
    Ok(img)
}

/// Check whether `input` supplies an image source.
pub fn has_file_input(input: &Value) -> bool {
    input.is_string()
        || ["file_base64", "data_uri", "base64", "path", "file"]
            .iter()
            .any(|k| input.get(*k).and_then(Value::as_str).is_some())
}

pub fn dims(input: &Value, fallback: (u32, u32)) -> (u32, u32) {
    (
        u64_or(input, "width", u64::from(fallback.0)).min(MAX_IMG_DIM) as u32,
        u64_or(input, "height", u64::from(fallback.1)).min(MAX_IMG_DIM) as u32,
    )
}

pub fn dims_nonzero(input: &Value, fallback: (u32, u32)) -> (u32, u32) {
    (
        u64_or(input, "width", u64::from(fallback.0)).clamp(1, MAX_IMG_DIM) as u32,
        u64_or(input, "height", u64::from(fallback.1)).clamp(1, MAX_IMG_DIM) as u32,
    )
}

pub fn input_format(input: &Value, default: &str) -> String {
    str_field(input, &["format", "to"])
        .map(str::to_lowercase)
        .filter(|s| valid_output_format(s))
        .unwrap_or_else(|| default.to_owned())
}

pub fn valid_output_format(fmt: &str) -> bool {
    matches!(
        fmt,
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "ico" | "tiff" | "tif"
    )
}

pub fn input_quality(input: &Value, default: u8) -> u8 {
    u64_or(input, "quality", u64::from(default)).clamp(1, 100) as u8
}

pub fn input_lossless(input: &Value) -> bool {
    bool_or(input, "lossless", false)
}

/// Composite RGBA over `bg` into an opaque RGB8 buffer (used before JPEG encoding).
pub fn composite_over_bg(img: &DynamicImage, bg: Rgba<u8>) -> image::RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = image::RgbImage::new(w, h);
    let br = f32::from(bg[0]);
    let bg_g = f32::from(bg[1]);
    let bb = f32::from(bg[2]);
    for (x, y, p) in rgba.enumerate_pixels() {
        let a = f32::from(p[3]) / 255.0;
        let inv = 1.0 - a;
        let r = (f32::from(p[0]) * a + br * inv).round().clamp(0.0, 255.0) as u8;
        let g = (f32::from(p[1]) * a + bg_g * inv).round().clamp(0.0, 255.0) as u8;
        let b = (f32::from(p[2]) * a + bb * inv).round().clamp(0.0, 255.0) as u8;
        out.put_pixel(x, y, image::Rgb([r, g, b]));
    }
    out
}

/// Porter-Duff SRC_OVER alpha blend of straight-alpha `src` over `dst`.
#[inline]
pub fn blend_pixel_over(dst: &mut Rgba<u8>, src: Rgba<u8>) {
    let sa = f32::from(src[3]) / 255.0;
    if sa <= 0.0 {
        return;
    }
    if sa >= 1.0 {
        *dst = src;
        return;
    }
    let da = f32::from(dst[3]) / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-6 {
        *dst = Rgba([0, 0, 0, 0]);
        return;
    }
    for c in 0..3 {
        let num = f32::from(src[c]) * sa + f32::from(dst[c]) * da * (1.0 - sa);
        dst[c] = (num / out_a).round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// Overlay `src` onto `dst` using proper straight-alpha SRC_OVER blending.
pub fn overlay_alpha(dst: &mut RgbaImage, src: &RgbaImage, ox: i32, oy: i32) {
    let (dw, dh) = dst.dimensions();
    let (sw, sh) = src.dimensions();
    for sy in 0..sh {
        let dy = oy + sy as i32;
        if dy < 0 || dy >= dh as i32 {
            continue;
        }
        for sx in 0..sw {
            let dx = ox + sx as i32;
            if dx < 0 || dx >= dw as i32 {
                continue;
            }
            let sp = *src.get_pixel(sx, sy);
            if sp[3] > 0 {
                let dp = dst.get_pixel_mut(dx as u32, dy as u32);
                blend_pixel_over(dp, sp);
            }
        }
    }
}

/// Encode `img` into `format` using lossy `webp` (`quality < 100 && !lossless`) and white/custom alpha compositing for JPEG.
pub fn encode_with_options(
    img: &DynamicImage,
    format: &str,
    quality: u8,
    bg: Option<Rgba<u8>>,
    lossless: bool,
    best_png: bool,
) -> Result<(Vec<u8>, &'static str, &'static str)> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err(ToolError::new(
            ErrorCode::EncodeError,
            "không thể mã hóa ảnh có kích thước 0",
        ));
    }
    let mut out = Cursor::new(Vec::new());
    match format.to_lowercase().as_str() {
        "jpg" | "jpeg" => {
            let rgb = composite_over_bg(img, bg.unwrap_or(Rgba([255, 255, 255, 255])));
            let mut enc =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
            enc.encode(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                ExtendedColorType::Rgb8,
            )
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            Ok((out.into_inner(), "image/jpeg", "jpg"))
        }
        "webp" => {
            if w > 16383 || h > 16383 {
                return Err(ToolError::new(
                    ErrorCode::TooLarge,
                    "WebP giới hạn tối đa 16383px mỗi cạnh",
                ));
            }
            if lossless || quality >= 100 {
                img.write_to(&mut out, ImageFormat::WebP)
                    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                Ok((out.into_inner(), "image/webp", "webp"))
            } else {
                let q = f32::from(quality.clamp(1, 99));
                let has_transparency =
                    img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p[3] < 255);
                let encoded = if has_transparency {
                    let rgba = img.to_rgba8();
                    webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height()).encode(q)
                } else {
                    let rgb = img.to_rgb8();
                    webp::Encoder::from_rgb(rgb.as_raw(), rgb.width(), rgb.height()).encode(q)
                };
                Ok((encoded.to_vec(), "image/webp", "webp"))
            }
        }
        "png" => {
            let rgba = img.to_rgba8();
            if best_png {
                let enc = PngEncoder::new_with_quality(
                    &mut out,
                    CompressionType::Best,
                    PngFilter::Adaptive,
                );
                enc.write_image(rgba.as_raw(), w, h, ExtendedColorType::Rgba8)
                    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            } else {
                img.write_to(&mut out, ImageFormat::Png)
                    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            }
            Ok((out.into_inner(), "image/png", "png"))
        }
        "bmp" => {
            img.write_to(&mut out, ImageFormat::Bmp)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            Ok((out.into_inner(), "image/bmp", "bmp"))
        }
        "gif" => {
            img.write_to(&mut out, ImageFormat::Gif)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            Ok((out.into_inner(), "image/gif", "gif"))
        }
        "ico" => {
            let resized = if w > 256 || h > 256 {
                img.resize(256, 256, image::imageops::FilterType::Lanczos3)
            } else {
                img.clone()
            };
            let rgba = resized.to_rgba8();
            let frame = IcoFrame::as_png(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                ExtendedColorType::Rgba8,
            )
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            IcoEncoder::new(&mut out)
                .encode_images(&[frame])
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            Ok((out.into_inner(), "image/x-icon", "ico"))
        }
        "tiff" | "tif" => {
            img.write_to(&mut out, ImageFormat::Tiff)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            Ok((out.into_inner(), "image/tiff", "tiff"))
        }
        other => Err(ToolError::field(
            "format",
            format!("định dạng `{other}` chưa hỗ trợ"),
        )),
    }
}

pub fn encode(
    img: &DynamicImage,
    format: &str,
    quality: u8,
) -> Result<(Vec<u8>, &'static str, &'static str)> {
    encode_with_options(img, format, quality, None, false, false)
}

pub fn art(img: &DynamicImage, name: &str, format: &str, quality: u8) -> Result<Artifact> {
    let (data, mime, ext) = encode(img, format, quality)?;
    Ok(Artifact::new(format!("{name}.{ext}"), mime, data))
}

pub fn art_with_options(
    img: &DynamicImage,
    name: &str,
    format: &str,
    quality: u8,
    bg: Option<Rgba<u8>>,
    lossless: bool,
    best_png: bool,
) -> Result<Artifact> {
    let (data, mime, ext) = encode_with_options(img, format, quality, bg, lossless, best_png)?;
    Ok(Artifact::new(format!("{name}.{ext}"), mime, data))
}

/// Encode a multi-resolution `.ico` containing PNG-encoded frames for each size in `sizes` (`1..=256`).
pub fn encode_multi_ico(base: &DynamicImage, sizes: &[u32]) -> Result<Vec<u8>> {
    let mut frames_data: Vec<(u32, Vec<u8>)> = Vec::new();
    for &s in sizes {
        let sz = s.clamp(1, 256);
        let resized = base.resize_exact(sz, sz, image::imageops::FilterType::Lanczos3);
        let rgba = resized.to_rgba8();
        let mut png_bytes = Vec::new();
        PngEncoder::new_with_quality(&mut png_bytes, CompressionType::Best, PngFilter::Adaptive)
            .write_image(rgba.as_raw(), sz, sz, ExtendedColorType::Rgba8)
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
        frames_data.push((sz, png_bytes));
    }
    let frames: Vec<IcoFrame<'_>> = frames_data
        .iter()
        .map(|(sz, bytes)| {
            IcoFrame::with_encoded(bytes.as_slice(), *sz, *sz, ExtendedColorType::Rgba8)
        })
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    let mut out = Vec::new();
    IcoEncoder::new(&mut out)
        .encode_images(&frames)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    Ok(out)
}

pub fn filter_type_from_str(s: &str) -> image::imageops::FilterType {
    match s.to_lowercase().as_str() {
        "nearest" | "pixel" => image::imageops::FilterType::Nearest,
        "triangle" | "bilinear" => image::imageops::FilterType::Triangle,
        "catmullrom" | "bicubic" => image::imageops::FilterType::CatmullRom,
        "gaussian" => image::imageops::FilterType::Gaussian,
        _ => image::imageops::FilterType::Lanczos3,
    }
}

pub fn fit_cover_filter(
    img: &DynamicImage,
    w: u32,
    h: u32,
    filter: image::imageops::FilterType,
) -> DynamicImage {
    let (iw, ih) = img.dimensions();
    if iw == 0 || ih == 0 {
        return DynamicImage::new_rgba8(w.max(1), h.max(1));
    }
    let scale = (f64::from(w) / f64::from(iw)).max(f64::from(h) / f64::from(ih));
    let nw = (f64::from(iw) * scale).round().max(1.0) as u32;
    let nh = (f64::from(ih) * scale).round().max(1.0) as u32;
    let resized = img.resize_exact(nw, nh, filter);
    let x = (nw.saturating_sub(w)) / 2;
    let y = (nh.saturating_sub(h)) / 2;
    resized.crop_imm(x, y, w.min(nw), h.min(nh))
}

pub fn fit_cover(img: &DynamicImage, w: u32, h: u32) -> DynamicImage {
    fit_cover_filter(img, w, h, image::imageops::FilterType::Lanczos3)
}

/// Resize proportionally to fit inside `(w, h)` without distortion.
pub fn fit_inside(
    img: &DynamicImage,
    w: u32,
    h: u32,
    filter: image::imageops::FilterType,
    no_upscale: bool,
) -> DynamicImage {
    let (iw, ih) = img.dimensions();
    if iw == 0 || ih == 0 {
        return DynamicImage::new_rgba8(w.max(1), h.max(1));
    }
    let mut scale = (f64::from(w) / f64::from(iw)).min(f64::from(h) / f64::from(ih));
    if no_upscale {
        scale = scale.min(1.0);
    }
    let nw = (f64::from(iw) * scale).round().max(1.0) as u32;
    let nh = (f64::from(ih) * scale).round().max(1.0) as u32;
    if (nw, nh) == (iw, ih) {
        img.clone()
    } else {
        img.resize_exact(nw, nh, filter)
    }
}

/// Resize proportionally inside `(w, h)` and pad onto `(w, h)` canvas with `bg`.
pub fn fit_contain_pad(
    img: &DynamicImage,
    w: u32,
    h: u32,
    filter: image::imageops::FilterType,
    bg: Rgba<u8>,
    no_upscale: bool,
) -> DynamicImage {
    let inner = fit_inside(img, w, h, filter, no_upscale);
    if inner.dimensions() == (w, h) {
        return inner;
    }
    let mut canvas = RgbaImage::from_pixel(w.max(1), h.max(1), bg);
    let ox = (w.saturating_sub(inner.width()) / 2) as i32;
    let oy = (h.saturating_sub(inner.height()) / 2) as i32;
    overlay_alpha(&mut canvas, &inner.to_rgba8(), ox, oy);
    DynamicImage::ImageRgba8(canvas)
}

/// Parse `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`, `rgba(...)`, or CSS color names.
pub fn parse_color(raw: &str, default_alpha: u8) -> Option<Rgba<u8>> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    match lower.as_str() {
        "transparent" | "none" => return Some(Rgba([0, 0, 0, 0])),
        "white" => return Some(Rgba([255, 255, 255, default_alpha])),
        "black" => return Some(Rgba([0, 0, 0, default_alpha])),
        "red" => return Some(Rgba([255, 0, 0, default_alpha])),
        "green" => return Some(Rgba([0, 128, 0, default_alpha])),
        "blue" => return Some(Rgba([0, 0, 255, default_alpha])),
        "yellow" => return Some(Rgba([255, 255, 0, default_alpha])),
        "cyan" => return Some(Rgba([0, 255, 255, default_alpha])),
        "magenta" => return Some(Rgba([255, 0, 255, default_alpha])),
        "gray" | "grey" => return Some(Rgba([128, 128, 128, default_alpha])),
        "orange" => return Some(Rgba([255, 165, 0, default_alpha])),
        _ => {}
    }
    if let Some(hex) = lower.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let nibble = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|v| v * 17);
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        return match hex.len() {
            3 => Some(Rgba([nibble(0)?, nibble(1)?, nibble(2)?, default_alpha])),
            4 => Some(Rgba([nibble(0)?, nibble(1)?, nibble(2)?, nibble(3)?])),
            6 => Some(Rgba([byte(0)?, byte(2)?, byte(4)?, default_alpha])),
            8 => Some(Rgba([byte(0)?, byte(2)?, byte(4)?, byte(6)?])),
            _ => None,
        };
    }
    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 3 || parts.len() == 4 {
            let r: f64 = parts[0].parse().ok()?;
            let g: f64 = parts[1].parse().ok()?;
            let b: f64 = parts[2].parse().ok()?;
            let a = if parts.len() == 4 {
                let av: f64 = parts[3].parse().ok()?;
                if av <= 1.0 {
                    (av * 255.0).round().clamp(0.0, 255.0) as u8
                } else {
                    av.round().clamp(0.0, 255.0) as u8
                }
            } else {
                default_alpha
            };
            return Some(Rgba([
                r.round().clamp(0.0, 255.0) as u8,
                g.round().clamp(0.0, 255.0) as u8,
                b.round().clamp(0.0, 255.0) as u8,
                a,
            ]));
        }
    }
    None
}

pub fn hex_rgba(hex: &str, alpha: u8) -> Rgba<u8> {
    let mut c = parse_color(hex, alpha).unwrap_or(Rgba([0, 0, 0, alpha]));
    if alpha < 255 && c[3] == 255 {
        c[3] = alpha;
    }
    c
}

pub fn rgba_hex(c: Rgba<u8>) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub fn sanitize_svg_color(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('#')
        && matches!(trimmed.len(), 4 | 5 | 7 | 9)
        && trimmed[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return trimmed.to_owned();
    }
    if trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '(' | ')' | ',' | '.' | '%' | ' ' | '#'))
        && !trimmed.is_empty()
    {
        return html_escape(trimmed);
    }
    "#0f766e".to_owned()
}

pub fn unpremultiply_rgba(data: &[u8], w: u32, h: u32) -> RgbaImage {
    let mut out = RgbaImage::new(w, h);
    for (dst, src) in out.pixels_mut().zip(data.as_chunks::<4>().0) {
        let a = src[3];
        if a == 0 {
            *dst = Rgba([0, 0, 0, 0]);
        } else if a == 255 {
            *dst = Rgba([src[0], src[1], src[2], 255]);
        } else {
            let af = f32::from(a);
            let unpre = |v: u8| ((f32::from(v) * 255.0) / af).round().clamp(0.0, 255.0) as u8;
            *dst = Rgba([unpre(src[0]), unpre(src[1]), unpre(src[2]), a]);
        }
    }
    out
}

/// Render an SVG string using [`crate::common::usvg_options`] so Vietnamese and monospace `<text>` render cleanly.
pub fn render_svg_str(
    raw: &str,
    target_w: Option<u32>,
    target_h: Option<u32>,
    scale_opt: Option<f32>,
) -> Result<RgbaImage> {
    let opts = usvg_options();
    let tree = resvg::usvg::Tree::from_str(raw, &opts)
        .map_err(|e| ToolError::field("svg", e.to_string()))?;
    let tw = tree.size().width().max(1.0);
    let th = tree.size().height().max(1.0);
    let (sx, sy) = match (scale_opt, target_w, target_h) {
        (Some(s), _, _) => {
            let eff = s
                .clamp(0.05, 8.0)
                .min(4096.0 / tw)
                .min(4096.0 / th)
                .max(0.001);
            (eff, eff)
        }
        (None, Some(w), Some(h)) => {
            let sx = (w.clamp(1, 4096) as f32 / tw).max(0.001);
            let sy = (h.clamp(1, 4096) as f32 / th).max(0.001);
            (sx, sy)
        }
        (None, Some(w), None) => {
            let s = (w.clamp(1, 4096) as f32 / tw).min(4096.0 / th).max(0.001);
            (s, s)
        }
        (None, None, Some(h)) => {
            let s = (h.clamp(1, 4096) as f32 / th).min(4096.0 / tw).max(0.001);
            (s, s)
        }
        (None, None, None) => {
            let eff = 1.0_f32.min(4096.0 / tw).min(4096.0 / th).max(0.001);
            (eff, eff)
        }
    };
    let w = (tw * sx).round().clamp(1.0, 4096.0) as u32;
    let h = (th * sy).round().clamp(1.0, 4096.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| ToolError::new(ErrorCode::Internal, "không tạo được pixmap"))?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );
    Ok(unpremultiply_rgba(pixmap.data(), w, h))
}

/// Measure horizontal advance width and ascent height of `text` in pixels.
pub fn measure_text(font: &FontRef<'_>, size: f32, text: &str) -> (f32, f32) {
    let scaled = font.as_scaled(PxScale::from(size));
    let mut w = 0.0_f32;
    let mut prev = None;
    for ch in text.chars() {
        let gid = scaled.glyph_id(ch);
        if let Some(p) = prev {
            w += scaled.kern(p, gid);
        }
        w += scaled.h_advance(gid);
        prev = Some(gid);
    }
    (w, scaled.ascent() - scaled.descent())
}

/// Wrap text preserving explicit `\n` lines and measuring glyph widths accurately.
pub fn wrap_text_measured(
    font: &FontRef<'_>,
    size: f32,
    text: &str,
    max_width: f32,
) -> Vec<String> {
    let limit = max_width.max(size);
    let mut out = Vec::new();
    for raw_line in text.split('\n') {
        if raw_line.trim().is_empty() {
            out.push(String::new());
            continue;
        }
        let mut cur = String::new();
        for word in raw_line.split_whitespace() {
            let candidate = if cur.is_empty() {
                word.to_owned()
            } else {
                format!("{cur} {word}")
            };
            if !cur.is_empty() && measure_text(font, size, &candidate).0 > limit {
                out.push(std::mem::take(&mut cur));
            }
            if cur.is_empty() && measure_text(font, size, word).0 > limit {
                // Break ultra-long unspaced tokens by character.
                let mut part = String::new();
                for ch in word.chars() {
                    part.push(ch);
                    if measure_text(font, size, &part).0 > limit && part.chars().count() > 1 {
                        part.pop();
                        out.push(std::mem::take(&mut part));
                        part.push(ch);
                    }
                }
                cur = part;
            } else if cur.is_empty() {
                cur.push_str(word);
            } else {
                cur.push(' ');
                cur.push_str(word);
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Render straight-alpha anti-aliased text onto `img` with proper Porter-Duff `SRC_OVER` blending.
pub fn draw_text_alpha(
    img: &mut RgbaImage,
    font: &FontRef<'_>,
    color: Rgba<u8>,
    x: f32,
    y: f32,
    size: f32,
    text: &str,
) {
    if color[3] == 0 || text.is_empty() {
        return;
    }
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let mut pen_x = 0.0_f32;
    let baseline_y = scaled.ascent();
    let mut prev = None;
    for ch in text.chars() {
        let gid = scaled.glyph_id(ch);
        if let Some(p) = prev {
            pen_x += scaled.kern(p, gid);
        }
        let glyph = gid.with_scale_and_position(scale, point(pen_x, baseline_y));
        pen_x += scaled.h_advance(gid);
        prev = Some(gid);
        if let Some(outlined) = scaled.outline_glyph(glyph) {
            let bb = outlined.px_bounds();
            outlined.draw(|gx, gy, cov| {
                let cov = cov.clamp(0.0, 1.0);
                if cov <= 0.001 {
                    return;
                }
                let px = gx as i32 + x.round() as i32 + bb.min.x.round() as i32;
                let py = gy as i32 + y.round() as i32 + bb.min.y.round() as i32;
                if (0..iw).contains(&px) && (0..ih).contains(&py) {
                    let a = (f32::from(color[3]) * cov).round().clamp(0.0, 255.0) as u8;
                    if a > 0 {
                        let dst = img.get_pixel_mut(px as u32, py as u32);
                        blend_pixel_over(dst, Rgba([color[0], color[1], color[2], a]));
                    }
                }
            });
        }
    }
}

pub struct WrappedTextBox<'a> {
    pub x: i32,
    pub y: i32,
    pub size: f32,
    pub color: Rgba<u8>,
    pub max_width: u32,
    pub align: &'a str,
}

pub fn draw_wrapped_alpha(img: &mut RgbaImage, text: &str, opts: WrappedTextBox<'_>) {
    let Some(font) = NOTO_FONT.as_ref() else {
        return;
    };
    let lines = wrap_text_measured(font, opts.size, text, opts.max_width as f32);
    let line_h = opts.size * 1.28;
    for (idx, line) in lines.iter().enumerate() {
        let lw = measure_text(font, opts.size, line).0;
        let lx = match opts.align {
            "center" => opts.x as f32 + (opts.max_width as f32 - lw) * 0.5,
            "right" => opts.x as f32 + (opts.max_width as f32 - lw),
            _ => opts.x as f32,
        };
        let ly = opts.y as f32 + idx as f32 * line_h;
        draw_text_alpha(img, font, opts.color, lx, ly, opts.size, line);
    }
}

pub fn blend_scalar(a: u8, b: u8, t: f64) -> u8 {
    (f64::from(a) + (f64::from(b) - f64::from(a)) * t)
        .clamp(0.0, 255.0)
        .round() as u8
}

/// Package `(filename, bytes)` pairs into a sanitized ZIP archive artifact.
pub fn make_zip_artifact(zip_name: &str, entries: &[(String, Vec<u8>)]) -> Result<Artifact> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let zopts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut seen: HashSet<String> = HashSet::new();
        for (raw_name, data) in entries {
            // Preserve safe relative subfolder structure like `ios/AppIcon.appiconset/icon.png`
            let clean_parts: Vec<String> = raw_name
                .split(['/', '\\'])
                .filter(|p| !p.is_empty() && *p != "." && *p != "..")
                .map(sanitize_filename)
                .collect();
            let mut path = if clean_parts.is_empty() {
                "file.bin".to_owned()
            } else {
                clean_parts.join("/")
            };
            if seen.contains(&path) {
                let (stem, ext) = match path.rsplit_once('.') {
                    Some((s, e)) => (s.to_owned(), format!(".{e}")),
                    None => (path.clone(), String::new()),
                };
                let mut n = 2usize;
                loop {
                    let cand = format!("{stem}_{n}{ext}");
                    if !seen.contains(&cand) {
                        path = cand;
                        break;
                    }
                    n += 1;
                }
            }
            seen.insert(path.clone());
            zw.start_file(&path, zopts)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            zw.write_all(data)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
        }
        zw.finish()
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    }
    Ok(Artifact::new(
        sanitize_filename(zip_name),
        "application/zip",
        buf.into_inner(),
    ))
}
