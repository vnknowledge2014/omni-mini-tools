//! Compression, web optimization, format conversion, SVG rasterization, and resizing.

use super::helpers::*;
use crate::common::*;
use image::imageops::FilterType;
use image::{AnimationDecoder as _, DynamicImage, GenericImageView, Rgba, RgbaImage};
use omni_utility_core::{
    sanitize_filename, Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput,
};
use serde_json::{json, Value};
use std::io::Cursor;

fn resize_for_max_edge(
    img: DynamicImage,
    max_w: u32,
    max_h: u32,
    filter: FilterType,
) -> DynamicImage {
    let (iw, ih) = img.dimensions();
    if iw <= max_w && ih <= max_h {
        return img;
    }
    fit_inside(&img, max_w, max_h, filter, true)
}

fn encode_under_kb(
    img: &DynamicImage,
    target_fmt: &str,
    init_quality: u8,
    max_kb: Option<u64>,
    bg: Option<Rgba<u8>>,
    lossless: bool,
) -> Result<(Artifact, u8)> {
    let mut best_art = art_with_options(
        img,
        "optimized",
        target_fmt,
        init_quality,
        bg,
        lossless,
        true,
    )?;
    let mut best_q = init_quality;
    let Some(limit_kb) = max_kb.filter(|&k| k > 0) else {
        return Ok((best_art, best_q));
    };
    let limit_bytes = (limit_kb as usize).saturating_mul(1024);
    if best_art.bytes.len() <= limit_bytes || !matches!(target_fmt, "jpg" | "jpeg" | "webp") {
        return Ok((best_art, best_q));
    }
    // Binary search quality 10..=init_quality for lossy JPEG/WebP.
    let mut lo = 10u8;
    let mut hi = init_quality.min(98);
    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        let cand = art_with_options(img, "optimized", target_fmt, mid, bg, false, true)?;
        if cand.bytes.len() <= limit_bytes {
            best_art = cand;
            best_q = mid;
            if mid == 98 {
                break;
            }
            lo = mid + 1;
        } else {
            if cand.bytes.len() < best_art.bytes.len() {
                best_art = cand;
                best_q = mid;
            }
            if mid == 0 {
                break;
            }
            hi = mid.saturating_sub(1);
            if hi < lo {
                break;
            }
        }
    }
    Ok((best_art, best_q))
}

fn optimize_single(
    raw_bytes: &[u8],
    name: &str,
    slug: &str,
    input: &Value,
    quality_default: u8,
) -> Result<(Artifact, Value)> {
    let img = load_from_bytes(raw_bytes)?;
    let preset =
        str_field(input, &["preset", "purpose", "mode"]).unwrap_or(if slug == "toi-uu-anh-web" {
            "website"
        } else {
            "custom"
        });
    let (preset_edge, preset_q, preset_kb): (u32, u8, Option<u64>) =
        match preset.to_lowercase().as_str() {
            "website" | "web" => (1920, 82, None),
            "social" | "mang-xa-hoi" => (1600, 85, None),
            "email" | "zalo" | "email-zalo" => (1200, 75, Some(300)),
            "thumbnail" | "anh-thu-nho" => (640, 78, Some(150)),
            _ => (
                u64_or(input, "max_width", 1920).clamp(1, MAX_IMG_DIM) as u32,
                quality_default,
                None,
            ),
        };
    let explicit_edge = input.get("max_edge").and_then(Value::as_u64);
    let explicit_mw = input.get("max_width").and_then(Value::as_u64);
    let explicit_mh = input.get("max_height").and_then(Value::as_u64);
    let max_w = explicit_mw
        .or(explicit_edge)
        .map_or(preset_edge, |v| v.clamp(1, MAX_IMG_DIM) as u32);
    let max_h = explicit_mh
        .or(explicit_edge)
        .map_or(preset_edge, |v| v.clamp(1, MAX_IMG_DIM) as u32);

    let img = resize_for_max_edge(img, max_w, max_h, FilterType::Lanczos3);
    let target = str_field(input, &["format", "to"])
        .filter(|s| valid_output_format(&s.to_lowercase()))
        .map(str::to_lowercase)
        .unwrap_or_else(|| {
            if slug == "toi-uu-anh-web" || img.color().has_alpha() {
                "webp".to_owned()
            } else {
                "jpg".to_owned()
            }
        });
    let q = input_quality(input, preset_q);
    let lossless = input_lossless(input);
    let max_kb = input.get("max_kb").and_then(Value::as_u64).or(preset_kb);
    let bg = str_field(input, &["background", "bg"]).and_then(|s| parse_color(s, 255));

    let (mut artifact, used_q) = encode_under_kb(&img, &target, q, max_kb, bg, lossless)?;
    let ext = artifact.filename.rsplit('.').next().unwrap_or(&target);
    let clean_stem = sanitize_filename(name)
        .rsplit_once('.')
        .map_or_else(|| sanitize_filename(name), |(s, _)| s.to_owned());
    artifact.filename = format!("{clean_stem}.{ext}");

    let before = raw_bytes.len();
    let after = artifact.bytes.len();
    let saved_pct = if before > 0 {
        (((before as f64 - after as f64) / before as f64) * 10000.0).round() / 100.0
    } else {
        0.0
    };
    let meta = json!({
        "name": artifact.filename,
        "width": img.width(),
        "height": img.height(),
        "before_bytes": before,
        "after_bytes": after,
        "bytes": after,
        "saved_percent": saved_pct,
        "format": target,
        "quality": used_q,
        "lossless": lossless || (target == "webp" && used_q == 100),
    });
    Ok((artifact, meta))
}

pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let format = input_format(input, "png");
    let quality = input_quality(input, 82);
    let lossless = input_lossless(input);
    let bg = str_field(input, &["background", "bg"]).and_then(|s| parse_color(s, 255));

    match slug {
        "nen-anh" | "toi-uu-anh-web" => {
            if let Some(files) = input
                .get("files")
                .and_then(Value::as_array)
                .filter(|a| !a.is_empty() && !has_file_input(input))
            {
                let mut artifacts = Vec::new();
                let mut items = Vec::new();
                let mut warnings = Vec::new();
                for (idx, f) in files.iter().enumerate() {
                    let raw = bytes(f, opts)?;
                    let fname = f.get("name").and_then(Value::as_str).unwrap_or("image");
                    let stem = if fname == "image" {
                        format!("optimized-{idx}")
                    } else {
                        fname.to_owned()
                    };
                    match optimize_single(&raw, &stem, slug, input, 82) {
                        Ok((art, meta)) => {
                            items.push(meta);
                            artifacts.push(art);
                        }
                        Err(e) => {
                            warnings.push(format!("ảnh {idx}: {}", e.message));
                        }
                    }
                }
                if artifacts.is_empty() {
                    return Err(ToolError::field(
                        "files",
                        "không đọc được ảnh nào trong danh sách",
                    ));
                }
                if artifacts.len() > 1 || bool_or(input, "zip", false) {
                    let zip_entries: Vec<(String, Vec<u8>)> = artifacts
                        .iter()
                        .map(|a| (a.filename.clone(), a.bytes.clone()))
                        .collect();
                    artifacts.push(make_zip_artifact("optimized.zip", &zip_entries)?);
                }
                return Ok(ToolOutput {
                    result: json!({
                        "count": items.len(),
                        "items": items,
                    }),
                    artifacts,
                    warnings,
                });
            }
            let raw = bytes(input, opts)?;
            let (artifact, meta) = optimize_single(&raw, "optimized", slug, input, 82)?;
            Ok(ToolOutput {
                result: meta,
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "chuyen-dinh-dang-anh"
        | "avif-sang-jpg"
        | "avif-sang-png"
        | "bmp-sang-png"
        | "gif-sang-png"
        | "jpg-sang-png"
        | "jpg-sang-webp"
        | "png-sang-jpg"
        | "png-sang-webp"
        | "webp-sang-jpg"
        | "webp-sang-png" => {
            let to = if slug == "chuyen-dinh-dang-anh" {
                str_field(input, &["to"])
                    .map(str::to_lowercase)
                    .filter(|t| valid_output_format(t))
                    .unwrap_or_else(|| format.clone())
            } else {
                slug.rsplit("sang-").next().unwrap_or("png").to_owned()
            };

            if slug == "gif-sang-png"
                && (bool_or(input, "all_frames", false)
                    || str_field(input, &["mode"]) == Some("all_frames"))
            {
                let data = bytes(input, opts)?;
                let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(data))
                    .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                let mut artifacts = Vec::new();
                for frame in decoder.into_frames().take(500) {
                    let frame =
                        frame.map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                    let img = DynamicImage::ImageRgba8(frame.into_buffer());
                    artifacts.push(art(
                        &img,
                        &format!("frame-{:03}", artifacts.len()),
                        "png",
                        quality,
                    )?);
                }
                let frame_count = artifacts.len();
                if frame_count > 1 {
                    let entries: Vec<(String, Vec<u8>)> = artifacts
                        .iter()
                        .map(|a| (a.filename.clone(), a.bytes.clone()))
                        .collect();
                    artifacts.push(make_zip_artifact("gif-frames.zip", &entries)?);
                }
                return Ok(ToolOutput {
                    result: json!({"frames": frame_count, "format": "png"}),
                    artifacts,
                    warnings: vec![],
                });
            }

            if let Some(files) = input
                .get("files")
                .and_then(Value::as_array)
                .filter(|a| !a.is_empty() && !has_file_input(input))
            {
                let mut artifacts = Vec::new();
                let mut warnings = Vec::new();
                for (i, f) in files.iter().enumerate() {
                    let raw = bytes(f, opts)?;
                    let img = match load_from_bytes(&raw) {
                        Ok(im) => im,
                        Err(e) => {
                            warnings.push(format!("ảnh {i}: {}", e.message));
                            continue;
                        }
                    };
                    let img = if let Some(edge) = input.get("max_edge").and_then(Value::as_u64) {
                        let e = edge.clamp(1, MAX_IMG_DIM) as u32;
                        resize_for_max_edge(img, e, e, FilterType::Lanczos3)
                    } else {
                        img
                    };
                    let stem = f
                        .get("name")
                        .and_then(Value::as_str)
                        .and_then(|s| s.rsplit_once('.').map(|(a, _)| a).or(Some(s)))
                        .unwrap_or("converted");
                    let stem = if stem == "converted" {
                        format!("converted-{i}")
                    } else {
                        sanitize_filename(stem)
                    };
                    artifacts.push(art_with_options(
                        &img, &stem, &to, quality, bg, lossless, true,
                    )?);
                }
                if artifacts.is_empty() {
                    return Err(ToolError::field("files", "không chuyển đổi được ảnh nào"));
                }
                let count = artifacts.len();
                if count > 1 || bool_or(input, "zip", false) {
                    let entries: Vec<(String, Vec<u8>)> = artifacts
                        .iter()
                        .map(|a| (a.filename.clone(), a.bytes.clone()))
                        .collect();
                    artifacts.push(make_zip_artifact("converted.zip", &entries)?);
                }
                return Ok(ToolOutput {
                    result: json!({"count": count, "format": to}),
                    artifacts,
                    warnings,
                });
            }

            let raw = if slug == "chuyen-dinh-dang-anh" {
                if let Some(svg_txt) = str_field(input, &["svg"]) {
                    svg_txt.as_bytes().to_vec()
                } else {
                    bytes(input, opts)?
                }
            } else {
                bytes(input, opts)?
            };
            let img = load_from_bytes(&raw)?;
            let img = if let Some(edge) = input.get("max_edge").and_then(Value::as_u64) {
                let e = edge.clamp(1, MAX_IMG_DIM) as u32;
                resize_for_max_edge(img, e, e, FilterType::Lanczos3)
            } else {
                img
            };
            let artifact = art_with_options(&img, "converted", &to, quality, bg, lossless, false)?;
            Ok(ToolOutput {
                result: json!({
                    "width": img.width(),
                    "height": img.height(),
                    "format": to,
                    "bytes": artifact.bytes.len(),
                    "quality": quality,
                }),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "svg-sang-png" => {
            let raw = if let Some(s) = str_field(input, &["svg", "text"]) {
                s.to_owned()
            } else if has_file_input(input) {
                let b = bytes(input, opts)?;
                String::from_utf8(b).map_err(|e| {
                    ToolError::new(
                        ErrorCode::DecodeError,
                        format!("SVG UTF-8 không hợp lệ: {e}"),
                    )
                })?
            } else {
                return Err(ToolError::field("svg", "thiếu SVG"));
            };
            let scale_opt = input
                .get("scale")
                .and_then(Value::as_f64)
                .map(|s| s.clamp(0.05, 8.0) as f32);
            let tw = input
                .get("width")
                .and_then(Value::as_u64)
                .map(|v| v.clamp(1, 4096) as u32);
            let th = input
                .get("height")
                .and_then(Value::as_u64)
                .map(|v| v.clamp(1, 4096) as u32);
            let mut rgba = render_svg_str(&raw, tw, th, scale_opt)?;
            if let Some(bg_col) = bg {
                let mut filled = RgbaImage::from_pixel(rgba.width(), rgba.height(), bg_col);
                overlay_alpha(&mut filled, &rgba, 0, 0);
                rgba = filled;
            }
            let (w, h) = rgba.dimensions();
            let out_fmt = if valid_output_format(&format) {
                format.as_str()
            } else {
                "png"
            };
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(rgba),
                "image",
                out_fmt,
                quality,
                bg,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"width": w, "height": h, "format": out_fmt}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "doi-kich-thuoc-anh" => {
            let img = load(input, opts)?;
            let (iw, ih) = img.dimensions();
            let filter = filter_type_from_str(
                str_field(input, &["filter", "resample"]).unwrap_or("lanczos3"),
            );
            let no_upscale = bool_or(input, "no_upscale", false);
            let percent = input
                .get("percent")
                .and_then(Value::as_f64)
                .filter(|&p| p > 0.0);

            let out = if let Some(pct) = percent {
                let factor = (pct / 100.0).clamp(0.01, 20.0);
                let factor = if no_upscale { factor.min(1.0) } else { factor };
                let nw = ((f64::from(iw) * factor).round() as u32).clamp(1, MAX_IMG_DIM as u32);
                let nh = ((f64::from(ih) * factor).round() as u32).clamp(1, MAX_IMG_DIM as u32);
                img.resize_exact(nw, nh, filter)
            } else {
                let req_w = input
                    .get("width")
                    .and_then(Value::as_u64)
                    .filter(|&v| v > 0);
                let req_h = input
                    .get("height")
                    .and_then(Value::as_u64)
                    .filter(|&v| v > 0);
                let fit = str_field(input, &["fit"]).unwrap_or(if bool_or(input, "cover", false) {
                    "cover"
                } else if bool_or(input, "keep_aspect", false) {
                    "inside"
                } else {
                    "fill"
                });
                match (req_w, req_h) {
                    (Some(w), None) => {
                        let tw = (w.clamp(1, MAX_IMG_DIM) as u32).min(if no_upscale {
                            iw
                        } else {
                            MAX_IMG_DIM as u32
                        });
                        let th = ((f64::from(ih) * f64::from(tw) / f64::from(iw)).round() as u32)
                            .clamp(1, MAX_IMG_DIM as u32);
                        img.resize_exact(tw, th, filter)
                    }
                    (None, Some(h)) => {
                        let th = (h.clamp(1, MAX_IMG_DIM) as u32).min(if no_upscale {
                            ih
                        } else {
                            MAX_IMG_DIM as u32
                        });
                        let tw = ((f64::from(iw) * f64::from(th) / f64::from(ih)).round() as u32)
                            .clamp(1, MAX_IMG_DIM as u32);
                        img.resize_exact(tw, th, filter)
                    }
                    (Some(w), Some(h)) => {
                        let tw = w.clamp(1, MAX_IMG_DIM) as u32;
                        let th = h.clamp(1, MAX_IMG_DIM) as u32;
                        match fit.to_lowercase().as_str() {
                            "cover" => fit_cover_filter(&img, tw, th, filter),
                            "contain" => {
                                if let Some(pad_bg) = bg {
                                    fit_contain_pad(&img, tw, th, filter, pad_bg, no_upscale)
                                } else {
                                    fit_inside(&img, tw, th, filter, no_upscale)
                                }
                            }
                            "inside" => fit_inside(&img, tw, th, filter, no_upscale),
                            _ => {
                                let (fw, fh) = if no_upscale {
                                    (tw.min(iw), th.min(ih))
                                } else {
                                    (tw, th)
                                };
                                img.resize_exact(fw.max(1), fh.max(1), filter)
                            }
                        }
                    }
                    (None, None) => img,
                }
            };
            let (w, h) = out.dimensions();
            let artifact =
                art_with_options(&out, "resized", &format, quality, bg, lossless, false)?;
            Ok(ToolOutput {
                result: json!({
                    "width": w,
                    "height": h,
                    "original_width": iw,
                    "original_height": ih,
                }),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        _ => Err(ToolError::new(
            ErrorCode::Internal,
            format!("unexpected codec op `{slug}`"),
        )),
    }
}
