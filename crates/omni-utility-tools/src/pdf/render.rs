//! PDF rasterization (PDFium + lossy WebP / transparent PNG / JPEG / crop),
//! full embedded image extraction (`DCTDecode`, `FlateDecode`, Predictors, `Indexed`, `SMask`),
//! and text / HTML / word-count extraction.

use crate::common::*;
use lopdf::{Document, Object, ObjectId, Stream};
use omni_utility_core::{Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::{Cursor, Write as _};

use super::{
    deref_dict,
    font::{extract_text, extract_text_per_page},
    load_doc, merged_page_resources, name_opt, page_numbers, save,
};

use super::MAX_DPI;

pub(crate) fn pdfium() -> Result<pdfium_render::prelude::Pdfium> {
    let candidates = [
        std::env::var("OMNI_UTILITY_PDFIUM").unwrap_or_default(),
        "assets/pdfium/libpdfium.dylib".to_owned(),
        "/opt/homebrew/lib/libpdfium.dylib".to_owned(),
        "/usr/local/lib/libpdfium.dylib".to_owned(),
    ];
    for path in candidates {
        if path.is_empty() {
            continue;
        }
        if std::path::Path::new(&path).exists() {
            if let Ok(bindings) = pdfium_render::prelude::Pdfium::bind_to_library(&path) {
                return Ok(pdfium_render::prelude::Pdfium::new(bindings));
            }
        }
    }
    Err(
        ToolError::new(ErrorCode::UnsupportedCodec, "libpdfium not found")
            .hint("Set OMNI_UTILITY_PDFIUM=/path/libpdfium.dylib"),
    )
}

pub(crate) fn encode_webp_lossy_or_lossless(
    rgba: &::image::RgbaImage,
    quality: u8,
    lossless: bool,
) -> Result<Vec<u8>> {
    if lossless || quality >= 100 {
        let enc = webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height());
        return Ok(enc.encode_lossless().to_vec());
    }
    let enc = webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height());
    let mem = enc
        .encode_simple(false, f32::from(quality.clamp(1, 99)))
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("WebP encode: {e:?}")))?;
    Ok(mem.to_vec())
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CropRegion {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub(crate) fn render_pages(
    data: &[u8],
    pages: &[u32],
    dpi: u16,
    format: &str,
    quality: u8,
    crop: Option<CropRegion>,
    transparent_png: bool,
) -> Result<Vec<Artifact>> {
    use pdfium_render::prelude::*;
    let dpi = dpi.clamp(36, MAX_DPI as u16);
    let pdfium = pdfium()?;
    let doc = pdfium
        .load_pdf_from_byte_slice(data, None)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
    let mut out = Vec::new();
    let total = doc.pages().len();
    let lossless_webp = quality >= 100;

    for n in pages {
        if *n == 0 || *n > u32::from(total) {
            continue;
        }
        let page = doc
            .pages()
            .get((*n - 1) as u16)
            .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
        let target_w = (page.width().value * f32::from(dpi) / 72.0)
            .round()
            .max(1.0) as u32;
        let target_h = (page.height().value * f32::from(dpi) / 72.0)
            .round()
            .max(1.0) as u32;
        let mut cfg = PdfRenderConfig::new()
            .set_target_width(target_w as i32)
            .set_maximum_height(target_h as i32);
        if transparent_png && format == "png" {
            cfg = cfg.set_clear_color(PdfColor::new(0, 0, 0, 0));
        }
        let mut image = page
            .render_with_config(&cfg)
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?
            .as_image();

        if let Some(cr) = crop {
            let iw = image.width();
            let ih = image.height();
            let cx = (cr.x.max(0.0).round() as u32).min(iw.saturating_sub(1));
            let cy = (cr.y.max(0.0).round() as u32).min(ih.saturating_sub(1));
            let cw = (cr.width.max(1.0).round() as u32).min(iw - cx).max(1);
            let ch = (cr.height.max(1.0).round() as u32).min(ih - cy).max(1);
            image = image.crop_imm(cx, cy, cw, ch);
        }

        let rgba = image.into_rgba8();
        let mut buf = Vec::new();
        match format {
            "jpg" | "jpeg" => {
                // Composite RGBA over white so transparent regions don't turn black.
                let mut rgb = ::image::RgbImage::new(rgba.width(), rgba.height());
                for (x, y, p) in rgba.enumerate_pixels() {
                    let a = u16::from(p.0[3]);
                    let inv = 255 - a;
                    let r = ((u16::from(p.0[0]) * a + 255 * inv) / 255) as u8;
                    let g = ((u16::from(p.0[1]) * a + 255 * inv) / 255) as u8;
                    let b = ((u16::from(p.0[2]) * a + 255 * inv) / 255) as u8;
                    rgb.put_pixel(x, y, ::image::Rgb([r, g, b]));
                }
                let mut enc =
                    ::image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
                enc.encode(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    ::image::ExtendedColorType::Rgb8,
                )
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                out.push(Artifact::new(format!("page-{n}.jpg"), "image/jpeg", buf));
            }
            "webp" => {
                let webp_bytes = encode_webp_lossy_or_lossless(&rgba, quality, lossless_webp)?;
                out.push(Artifact::new(
                    format!("page-{n}.webp"),
                    "image/webp",
                    webp_bytes,
                ));
            }
            _ => {
                ::image::DynamicImage::ImageRgba8(rgba)
                    .write_to(&mut Cursor::new(&mut buf), ::image::ImageFormat::Png)
                    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                out.push(Artifact::new(format!("page-{n}.png"), "image/png", buf));
            }
        }
    }
    Ok(out)
}

fn bundle_artifacts_zip(artifacts: &[Artifact]) -> Result<Vec<u8>> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for a in artifacts {
            zw.start_file(&a.filename, opts)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            zw.write_all(&a.bytes)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
        }
        zw.finish()
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    }
    Ok(buf.into_inner())
}

pub(crate) fn run_render(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "pdf-to-jpg" | "pdf-to-png" | "pdf-to-webp" | "snapshot-pdf-page" | "pdf-to-images" => {
            let (mut doc, data, was_enc) = load_doc(input, opts)?;
            let all_pages: Vec<u32> = doc.get_pages().keys().copied().collect();
            let pages: Vec<u32> = if input.get("pages").is_some() || input.get("range").is_some() {
                page_numbers(input)?
            } else if slug == "snapshot-pdf-page" {
                vec![u64_or(input, "page", 1) as u32]
            } else {
                all_pages
            };
            let cleaned = if was_enc { save(&mut doc)? } else { data };

            let fmt = match slug {
                "pdf-to-jpg" => "jpg",
                "pdf-to-webp" => "webp",
                "pdf-to-images" | "snapshot-pdf-page" => {
                    match str_field(input, &["format"])
                        .unwrap_or("png")
                        .to_ascii_lowercase()
                        .as_str()
                    {
                        "jpg" | "jpeg" | "image/jpeg" => "jpg",
                        "webp" | "image/webp" => "webp",
                        _ => "png",
                    }
                }
                _ => "png",
            };
            let default_dpi = if slug == "snapshot-pdf-page" {
                200
            } else {
                150
            };
            let dpi = u64_or(input, "dpi", default_dpi).clamp(36, MAX_DPI) as u16;
            let quality = u64_or(input, "quality", 85).clamp(1, 100) as u8;
            let transparent = bool_or(input, "transparent", false);

            let crop = if slug == "snapshot-pdf-page" {
                if let Some(c) = input.get("crop").filter(|v| v.is_object()) {
                    Some(CropRegion {
                        x: f64_or(c, "x", 0.0) as f32,
                        y: f64_or(c, "y", 0.0) as f32,
                        width: f64_or(c, "width", 200.0).max(1.0) as f32,
                        height: f64_or(c, "height", 200.0).max(1.0) as f32,
                    })
                } else if input.get("x").is_some()
                    || input.get("y").is_some()
                    || input.get("width").is_some()
                    || input.get("height").is_some()
                {
                    Some(CropRegion {
                        x: f64_or(input, "x", 0.0) as f32,
                        y: f64_or(input, "y", 0.0) as f32,
                        width: f64_or(input, "width", 200.0).max(1.0) as f32,
                        height: f64_or(input, "height", 200.0).max(1.0) as f32,
                    })
                } else {
                    None
                }
            } else {
                None
            };

            let artifacts = render_pages(&cleaned, &pages, dpi, fmt, quality, crop, transparent)?;
            let rendered_count = artifacts.len();
            let as_zip = bool_or(input, "as_zip", false) || bool_or(input, "zip", false);
            let final_artifacts = if as_zip && artifacts.len() > 1 {
                let zb = bundle_artifacts_zip(&artifacts)?;
                vec![Artifact::new("pages.zip", "application/zip", zb)]
            } else {
                artifacts
            };
            Ok(ToolOutput {
                result: json!({
                    "pages": rendered_count,
                    "dpi": dpi,
                    "format": fmt,
                    "quality": quality
                }),
                artifacts: final_artifacts,
                warnings: vec![],
            })
        }
        "extract-pdf-images" => extract_images_from_pdf(input, opts),
        "pdf-to-text" | "count-pdf-words" | "pdf-to-html" => {
            let (mut doc, data, was_enc) = load_doc(input, opts)?;
            let cleaned = if was_enc { save(&mut doc)? } else { data };

            if slug == "count-pdf-words" {
                let pages = extract_text_per_page(&cleaned)?;
                let mut per_page = Vec::with_capacity(pages.len());
                let mut total_words = 0usize;
                let mut total_chars = 0usize;
                let mut total_chars_no_ws = 0usize;
                let mut total_sentences = 0usize;
                let mut total_lines = 0usize;
                let mut total_paras = 0usize;

                for (idx, p) in pages.iter().enumerate() {
                    let w = p.split_whitespace().count();
                    let c = p.chars().count();
                    let c_ns = p.chars().filter(|ch| !ch.is_whitespace()).count();
                    let s = p
                        .split(['.', '!', '?', '…'])
                        .filter(|seg| !seg.trim().is_empty())
                        .count();
                    let l = p.lines().filter(|ln| !ln.trim().is_empty()).count();
                    let pa = p.split("\n\n").filter(|blk| !blk.trim().is_empty()).count();
                    total_words += w;
                    total_chars += c;
                    total_chars_no_ws += c_ns;
                    total_sentences += s;
                    total_lines += l;
                    total_paras += pa;
                    per_page.push(json!({"page": idx + 1, "words": w, "chars": c}));
                }
                let reading_min = ((total_words as f64 / 200.0) * 10.0).round() / 10.0;
                return Ok(ToolOutput::json(json!({
                    "words": total_words,
                    "chars": total_chars,
                    "chars_no_spaces": total_chars_no_ws,
                    "sentences": total_sentences,
                    "lines": total_lines,
                    "paragraphs": total_paras,
                    "reading_time_minutes": reading_min,
                    "pages": pages.len(),
                    "per_page": per_page,
                })));
            }

            if slug == "pdf-to-html" {
                let pages = extract_text_per_page(&cleaned)?;
                let embed_images = bool_or(input, "embed_images", false);
                let page_imgs: BTreeMap<usize, String> = if embed_images {
                    let nums: Vec<u32> = (1..=pages.len() as u32).collect();
                    if let Ok(arts) = render_pages(&cleaned, &nums, 110, "jpg", 80, None, false) {
                        arts.into_iter()
                            .enumerate()
                            .map(|(i, a)| (i + 1, b64(&a.bytes)))
                            .collect()
                    } else {
                        BTreeMap::new()
                    }
                } else {
                    BTreeMap::new()
                };

                let mut html = String::from(
                    "<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\">\
                     <style>body{font-family:system-ui,-apple-system,sans-serif;max-width:860px;margin:24px auto;padding:0 16px;line-height:1.6;color:#0f172a}\
                     .pdf-page{margin-bottom:32px;padding-bottom:24px;border-bottom:1px solid #e2e8f0}\
                     .page-num{font-size:12px;color:#64748b;margin-bottom:8px}\
                     h2{font-size:1.25rem;margin:16px 0 8px}p{margin:8px 0}ul{margin:8px 0 8px 20px}\
                     .page-img{max-width:100%;border:1px solid #cbd5e1;border-radius:6px;margin-top:12px}</style></head><body>",
                );
                let mut total_chars = 0usize;
                for (idx, ptext) in pages.iter().enumerate() {
                    let pno = idx + 1;
                    total_chars += ptext.len();
                    html.push_str(&format!("<section class=\"pdf-page\" data-page=\"{pno}\">"));
                    html.push_str(&format!("<div class=\"page-num\">Trang {pno}</div>"));
                    html.push_str(&semantic_text_to_html(ptext));
                    if let Some(img_b64) = page_imgs.get(&pno) {
                        html.push_str(&format!(
                            "<img class=\"page-img\" src=\"data:image/jpeg;base64,{img_b64}\" alt=\"Trang {pno}\">"
                        ));
                    }
                    html.push_str("</section>");
                }
                html.push_str("</body></html>");
                return Ok(ToolOutput {
                    result: json!({"chars": total_chars, "pages": pages.len(), "embedded_images": !page_imgs.is_empty()}),
                    artifacts: vec![Artifact::new(
                        "document.html",
                        "text/html; charset=utf-8",
                        html.into_bytes(),
                    )],
                    warnings: vec![],
                });
            }

            // pdf-to-text
            let include_headers = bool_or(input, "page_numbers", false)
                || bool_or(input, "include_page_headers", false);
            let pages = extract_text_per_page(&cleaned)
                .or_else(|_| extract_text(&cleaned).map(|t| vec![t]))?;
            let selected: Option<HashSet<u32>> =
                if input.get("pages").is_some() || input.get("range").is_some() {
                    Some(page_numbers(input)?.into_iter().collect())
                } else {
                    None
                };

            let mut page_entries = Vec::new();
            let mut combined = String::new();
            for (idx, pt) in pages.iter().enumerate() {
                let pno = (idx + 1) as u32;
                if selected.as_ref().is_some_and(|s| !s.contains(&pno)) {
                    continue;
                }
                page_entries.push(json!({"page": pno, "text": pt}));
                if !combined.is_empty() {
                    combined.push('\n');
                }
                if include_headers {
                    combined.push_str(&format!("--- Trang {pno} ---\n"));
                }
                combined.push_str(pt);
            }
            if combined.trim().is_empty() {
                return Err(ToolError::new(
                    ErrorCode::DecodeError,
                    "text not found in PDF",
                ));
            }
            let as_file = bool_or(input, "as_file", false) || bool_or(input, "artifact", false);
            let artifacts = if as_file {
                vec![Artifact::new(
                    "document.txt",
                    "text/plain; charset=utf-8",
                    combined.as_bytes().to_vec(),
                )]
            } else {
                vec![]
            };
            Ok(ToolOutput {
                result: json!({
                    "text": combined,
                    "page_count": page_entries.len(),
                    "pages": page_entries,
                }),
                artifacts,
                warnings: vec![],
            })
        }
        _ => Err(ToolError::new(ErrorCode::NotFound, "unknown render slug")),
    }
}

fn semantic_text_to_html(text: &str) -> String {
    let mut html = String::new();
    let mut in_list = false;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            continue;
        }
        if let Some(item) = line
            .strip_prefix("• ")
            .or_else(|| line.strip_prefix("- "))
            .or_else(|| line.strip_prefix("* "))
        {
            if !in_list {
                html.push_str("<ul>");
                in_list = true;
            }
            html.push_str(&format!("<li>{}</li>", html_escape(item)));
        } else {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            let is_heading = line.chars().count() <= 80
                && !line.ends_with('.')
                && !line.ends_with(',')
                && (line.chars().all(|c| !c.is_lowercase())
                    || line.starts_with("Chương ")
                    || line.starts_with("Phần "));
            if is_heading {
                html.push_str(&format!("<h2>{}</h2>", html_escape(line)));
            } else {
                html.push_str(&format!("<p>{}</p>", html_escape(line)));
            }
        }
    }
    if in_list {
        html.push_str("</ul>");
    }
    html
}

// =========================================================================
// Full PDF Image Extractor & Decoder (DCT, Flate + PNG/TIFF Predictor, Indexed, SMask)
// =========================================================================

#[derive(Debug, Clone)]
enum PdfColorSpace {
    Gray,
    Rgb,
    Cmyk,
    Indexed { base_comps: usize, palette: Vec<u8> },
}

fn resolve_colorspace(doc: &Document, cs_obj: Option<&Object>) -> PdfColorSpace {
    let Some(obj) = cs_obj else {
        return PdfColorSpace::Rgb;
    };
    let resolved = match obj {
        Object::Reference(id) => doc.get_object(*id).ok().unwrap_or(obj),
        _ => obj,
    };
    match resolved {
        Object::Name(n) => match n.as_slice() {
            b"DeviceGray" | b"CalGray" | b"G" => PdfColorSpace::Gray,
            b"DeviceCMYK" | b"CMYK" => PdfColorSpace::Cmyk,
            _ => PdfColorSpace::Rgb,
        },
        Object::Array(arr) => {
            let kind = arr.first().and_then(name_opt).unwrap_or("");
            match kind {
                "ICCBased" => {
                    if let Some(sid) = arr.get(1).and_then(|o| o.as_reference().ok()) {
                        if let Ok(Object::Stream(s)) = doc.get_object(sid) {
                            let n = s
                                .dict
                                .get(b"N")
                                .ok()
                                .and_then(|o| o.as_i64().ok())
                                .unwrap_or(3);
                            return match n {
                                1 => PdfColorSpace::Gray,
                                4 => PdfColorSpace::Cmyk,
                                _ => PdfColorSpace::Rgb,
                            };
                        }
                    }
                    PdfColorSpace::Rgb
                }
                "CalGray" => PdfColorSpace::Gray,
                "CalRGB" => PdfColorSpace::Rgb,
                "Indexed" | "I" => {
                    let base = resolve_colorspace(doc, arr.get(1));
                    let base_comps = match base {
                        PdfColorSpace::Gray => 1,
                        PdfColorSpace::Cmyk => 4,
                        _ => 3,
                    };
                    let palette = match arr.get(3) {
                        Some(Object::String(b, _)) => b.clone(),
                        Some(Object::Reference(id)) => match doc.get_object(*id) {
                            Ok(Object::Stream(st)) => st
                                .decompressed_content()
                                .unwrap_or_else(|_| st.content.clone()),
                            Ok(Object::String(b, _)) => b.clone(),
                            _ => Vec::new(),
                        },
                        _ => Vec::new(),
                    };
                    PdfColorSpace::Indexed {
                        base_comps,
                        palette,
                    }
                }
                "Separation" => PdfColorSpace::Gray,
                _ => PdfColorSpace::Rgb,
            }
        }
        _ => PdfColorSpace::Rgb,
    }
}

fn undo_tiff_predictor2(data: &mut [u8], width: usize, comps: usize, bpc: usize) {
    if bpc != 8 || comps == 0 || width == 0 {
        return;
    }
    let stride = width * comps;
    for row in data.chunks_exact_mut(stride) {
        for x in comps..stride {
            row[x] = row[x].wrapping_add(row[x - comps]);
        }
    }
}

fn unpack_row_samples(row: &[u8], count: usize, bpc: usize) -> Vec<u8> {
    match bpc {
        8 => row.iter().take(count).copied().collect(),
        16 => row
            .as_chunks::<2>()
            .0
            .iter()
            .take(count)
            .map(|c| c[0])
            .collect(),
        4 => {
            let mut out = Vec::with_capacity(count);
            for &b in row {
                if out.len() < count {
                    out.push((b >> 4) & 0x0F);
                }
                if out.len() < count {
                    out.push(b & 0x0F);
                }
            }
            out
        }
        2 => {
            let mut out = Vec::with_capacity(count);
            for &b in row {
                for shift in [6, 4, 2, 0] {
                    if out.len() < count {
                        out.push((b >> shift) & 0x03);
                    }
                }
            }
            out
        }
        1 => {
            let mut out = Vec::with_capacity(count);
            for &b in row {
                for shift in (0..8).rev() {
                    if out.len() < count {
                        out.push((b >> shift) & 1);
                    }
                }
            }
            out
        }
        _ => row.iter().take(count).copied().collect(),
    }
}

fn cmyk_to_rgb(c: u8, m: u8, y: u8, k: u8) -> [u8; 3] {
    let cf = 1.0 - f32::from(c) / 255.0;
    let mf = 1.0 - f32::from(m) / 255.0;
    let yf = 1.0 - f32::from(y) / 255.0;
    let kf = 1.0 - f32::from(k) / 255.0;
    [
        (255.0 * cf * kf).round().clamp(0.0, 255.0) as u8,
        (255.0 * mf * kf).round().clamp(0.0, 255.0) as u8,
        (255.0 * yf * kf).round().clamp(0.0, 255.0) as u8,
    ]
}

fn decode_raw_stream_for_image(doc: &Document, s: &Stream) -> Result<(Vec<u8>, bool /* is_dct */)> {
    let filters = s.filters().unwrap_or_default();
    if filters.is_empty() {
        return Ok((s.content.clone(), false));
    }
    if filters == [b"DCTDecode".as_slice()] {
        return Ok((s.content.clone(), true));
    }
    // Chain ending in DCTDecode (e.g. [FlateDecode, DCTDecode] or [ASCII85Decode, DCTDecode])
    if filters.last().copied() == Some(b"DCTDecode".as_slice()) {
        let mut tmp = s.clone();
        let prefix: Vec<Object> = filters[..filters.len() - 1]
            .iter()
            .map(|f| Object::Name(f.to_vec()))
            .collect();
        tmp.dict.set("Filter", Object::Array(prefix));
        if let Ok(inner) = tmp.decompressed_content() {
            return Ok((inner, true));
        }
    }
    let decoded = s
        .decompressed_content()
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
    // Check if TIFF Predictor 2 was specified (lopdf only handles PNG predictors 10..=15).
    let pred = s
        .dict
        .get(b"DecodeParms")
        .ok()
        .and_then(|o| deref_dict(doc, o))
        .and_then(|d| d.get(b"Predictor").ok())
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(1);
    let mut data = decoded;
    if pred == 2 {
        let w = s
            .dict
            .get(b"Width")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0) as usize;
        let bpc = s
            .dict
            .get(b"BitsPerComponent")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(8) as usize;
        let cs = resolve_colorspace(doc, s.dict.get(b"ColorSpace").ok());
        let comps = match cs {
            PdfColorSpace::Gray | PdfColorSpace::Indexed { .. } => 1,
            PdfColorSpace::Cmyk => 4,
            PdfColorSpace::Rgb => 3,
        };
        undo_tiff_predictor2(&mut data, w, comps, bpc);
    }
    Ok((data, false))
}

fn decode_gray_mask(doc: &Document, s: &Stream) -> Result<::image::GrayImage> {
    let w = s
        .dict
        .get(b"Width")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0) as u32;
    let h = s
        .dict
        .get(b"Height")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0) as u32;
    if w == 0 || h == 0 {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "mask has zero dimensions",
        ));
    }
    let bpc = s
        .dict
        .get(b"BitsPerComponent")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(8) as usize;
    let (bytes, is_dct) = decode_raw_stream_for_image(doc, s)?;
    if is_dct {
        let im = ::image::load_from_memory(&bytes)
            .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
        return Ok(im.to_luma8());
    }
    let row_bytes = (w as usize * bpc).div_ceil(8);
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h as usize {
        let row_slice = bytes.get(y * row_bytes..(y + 1) * row_bytes).unwrap_or(&[]);
        let unpacked = unpack_row_samples(row_slice, w as usize, bpc);
        for v in unpacked {
            let scaled = match bpc {
                1 => v * 255,
                2 => v * 85,
                4 => v * 17,
                _ => v,
            };
            out.push(scaled);
        }
        while out.len() < (y + 1) * w as usize {
            out.push(255);
        }
    }
    ::image::GrayImage::from_raw(w, h, out)
        .ok_or_else(|| ToolError::new(ErrorCode::DecodeError, "failed to create mask"))
}

pub(crate) fn decode_pdf_image_to_dynamic(
    doc: &Document,
    s: &Stream,
) -> Result<::image::DynamicImage> {
    let w = s
        .dict
        .get(b"Width")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0) as u32;
    let h = s
        .dict
        .get(b"Height")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0) as u32;
    if w == 0 || h == 0 || w > 30_000 || h > 30_000 {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "invalid PDF image dimensions",
        ));
    }

    let (raw_data, is_dct) = decode_raw_stream_for_image(doc, s)?;
    let mut base_img = if is_dct {
        ::image::load_from_memory(&raw_data)
            .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?
    } else {
        let is_mask = s
            .dict
            .get(b"ImageMask")
            .ok()
            .and_then(|o| o.as_bool().ok())
            .unwrap_or(false);
        let bpc = if is_mask {
            1usize
        } else {
            s.dict
                .get(b"BitsPerComponent")
                .ok()
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(8) as usize
        };
        let cs = if is_mask {
            PdfColorSpace::Gray
        } else {
            resolve_colorspace(doc, s.dict.get(b"ColorSpace").ok())
        };
        let comps = match cs {
            PdfColorSpace::Gray | PdfColorSpace::Indexed { .. } => 1,
            PdfColorSpace::Cmyk => 4,
            PdfColorSpace::Rgb => 3,
        };
        let invert = s
            .dict
            .get(b"Decode")
            .ok()
            .and_then(|o| o.as_array().ok())
            .and_then(|a| a.first().and_then(super::op_float))
            .is_some_and(|v| v > 0.5)
            && !matches!(cs, PdfColorSpace::Indexed { .. });

        let row_bytes = (w as usize * comps * bpc).div_ceil(8);
        let mut rgb_buf = Vec::with_capacity((w * h * 3) as usize);
        let scale_sample = |v: u8| -> u8 {
            let s_val = match bpc {
                1 => v * 255,
                2 => v * 85,
                4 => v * 17,
                _ => v,
            };
            if invert {
                255 - s_val
            } else {
                s_val
            }
        };

        for y in 0..h as usize {
            let row = raw_data
                .get(y * row_bytes..(y + 1) * row_bytes)
                .unwrap_or(&[]);
            let samples = unpack_row_samples(row, w as usize * comps, bpc);
            match &cs {
                PdfColorSpace::Gray => {
                    for x in 0..w as usize {
                        let g = scale_sample(*samples.get(x).unwrap_or(&0));
                        rgb_buf.extend_from_slice(&[g, g, g]);
                    }
                }
                PdfColorSpace::Rgb => {
                    for x in 0..w as usize {
                        let r = scale_sample(*samples.get(x * 3).unwrap_or(&0));
                        let g = scale_sample(*samples.get(x * 3 + 1).unwrap_or(&0));
                        let b = scale_sample(*samples.get(x * 3 + 2).unwrap_or(&0));
                        rgb_buf.extend_from_slice(&[r, g, b]);
                    }
                }
                PdfColorSpace::Cmyk => {
                    for x in 0..w as usize {
                        let c = scale_sample(*samples.get(x * 4).unwrap_or(&0));
                        let m = scale_sample(*samples.get(x * 4 + 1).unwrap_or(&0));
                        let yv = scale_sample(*samples.get(x * 4 + 2).unwrap_or(&0));
                        let k = scale_sample(*samples.get(x * 4 + 3).unwrap_or(&0));
                        let [r, g, b] = cmyk_to_rgb(c, m, yv, k);
                        rgb_buf.extend_from_slice(&[r, g, b]);
                    }
                }
                PdfColorSpace::Indexed {
                    base_comps,
                    palette,
                } => {
                    for x in 0..w as usize {
                        let idx = usize::from(*samples.get(x).unwrap_or(&0));
                        let off = idx * base_comps;
                        let [r, g, b] = match base_comps {
                            1 => {
                                let g = *palette.get(off).unwrap_or(&0);
                                [g, g, g]
                            }
                            4 => cmyk_to_rgb(
                                *palette.get(off).unwrap_or(&0),
                                *palette.get(off + 1).unwrap_or(&0),
                                *palette.get(off + 2).unwrap_or(&0),
                                *palette.get(off + 3).unwrap_or(&0),
                            ),
                            _ => [
                                *palette.get(off).unwrap_or(&0),
                                *palette.get(off + 1).unwrap_or(&0),
                                *palette.get(off + 2).unwrap_or(&0),
                            ],
                        };
                        rgb_buf.extend_from_slice(&[r, g, b]);
                    }
                }
            }
        }
        let rgb_img = ::image::RgbImage::from_raw(w, h, rgb_buf).ok_or_else(|| {
            ToolError::new(ErrorCode::DecodeError, "failed to construct RGB image")
        })?;
        ::image::DynamicImage::ImageRgb8(rgb_img)
    };

    // Composite /SMask alpha channel if present.
    if let Ok(sm_id) = s.dict.get(b"SMask").and_then(Object::as_reference) {
        if let Ok(Object::Stream(sm_stream)) = doc.get_object(sm_id) {
            if let Ok(mut mask) = decode_gray_mask(doc, sm_stream) {
                if mask.width() != base_img.width() || mask.height() != base_img.height() {
                    mask = ::image::imageops::resize(
                        &mask,
                        base_img.width(),
                        base_img.height(),
                        ::image::imageops::FilterType::Triangle,
                    );
                }
                let mut rgba = base_img.to_rgba8();
                for (px, a_px) in rgba.pixels_mut().zip(mask.pixels()) {
                    px.0[3] = a_px.0[0];
                }
                base_img = ::image::DynamicImage::ImageRgba8(rgba);
            }
        }
    }

    Ok(base_img)
}

fn collect_images_in_xobj_dict(
    doc: &Document,
    res_dict: &lopdf::Dictionary,
    page_num: Option<u32>,
    visited_forms: &mut HashSet<ObjectId>,
    seen_imgs: &mut HashSet<ObjectId>,
    out: &mut Vec<(ObjectId, Option<u32>)>,
) {
    let Some(xobjs) = res_dict
        .get(b"XObject")
        .ok()
        .and_then(|o| deref_dict(doc, o))
    else {
        return;
    };
    for (_, val) in xobjs.iter() {
        let Ok(id) = val.as_reference() else {
            continue;
        };
        let Ok(Object::Stream(s)) = doc.get_object(id) else {
            continue;
        };
        match s.dict.get(b"Subtype").ok().and_then(name_opt) {
            Some("Image") => {
                if seen_imgs.insert(id) {
                    out.push((id, page_num));
                }
            }
            Some("Form") if visited_forms.insert(id) => {
                let Some(sub_res) = s
                    .dict
                    .get(b"Resources")
                    .ok()
                    .and_then(|o| deref_dict(doc, o))
                else {
                    continue;
                };
                collect_images_in_xobj_dict(doc, sub_res, page_num, visited_forms, seen_imgs, out);
            }
            _ => {}
        }
    }
}

fn extract_images_from_pdf(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (doc, _, _) = load_doc(input, opts)?;
    let min_size = u64_or(input, "min_size", 1) as u32;
    let max_images = u64_or(input, "limit", 200).clamp(1, 500) as usize;
    let as_zip = bool_or(input, "as_zip", false) || bool_or(input, "zip", false);

    // Collect SMask IDs so we don't extract alpha masks as separate standalone grayscale images.
    let mut smask_ids = HashSet::new();
    for obj in doc.objects.values() {
        if let Object::Stream(s) = obj {
            if let Ok(sm) = s.dict.get(b"SMask").and_then(Object::as_reference) {
                smask_ids.insert(sm);
            }
        }
    }

    let mut visited_forms = HashSet::new();
    let mut seen_imgs = HashSet::new();
    let mut ordered_imgs: Vec<(ObjectId, Option<u32>)> = Vec::new();
    for (pno, pid) in doc.get_pages() {
        let res = merged_page_resources(&doc, pid);
        collect_images_in_xobj_dict(
            &doc,
            &res,
            Some(pno),
            &mut visited_forms,
            &mut seen_imgs,
            &mut ordered_imgs,
        );
    }
    for (&id, obj) in &doc.objects {
        if let Object::Stream(s) = obj {
            if s.dict.get(b"Subtype").ok().and_then(name_opt) == Some("Image")
                && seen_imgs.insert(id)
            {
                ordered_imgs.push((id, None));
            }
        }
    }

    let mut artifacts = Vec::new();
    let mut items_meta = Vec::new();

    for (id, page_opt) in ordered_imgs {
        if smask_ids.contains(&id) {
            continue;
        }
        if artifacts.len() >= max_images {
            break;
        }
        let Ok(Object::Stream(s)) = doc.get_object(id) else {
            continue;
        };
        let w = s
            .dict
            .get(b"Width")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0) as u32;
        let h = s
            .dict
            .get(b"Height")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0) as u32;
        if w < min_size || h < min_size {
            continue;
        }
        let has_smask = s.dict.get(b"SMask").is_ok();
        let filters = s.filters().unwrap_or_default();
        let cs = resolve_colorspace(&doc, s.dict.get(b"ColorSpace").ok());
        let cs_label = match cs {
            PdfColorSpace::Gray => "Gray",
            PdfColorSpace::Rgb => "RGB",
            PdfColorSpace::Cmyk => "CMYK",
            PdfColorSpace::Indexed { .. } => "Indexed",
        };

        // Direct JPEG passthrough when DCTDecode without SMask and non-CMYK.
        if !has_smask
            && filters.last().copied() == Some(b"DCTDecode".as_slice())
            && !matches!(cs, PdfColorSpace::Cmyk)
        {
            if let Ok((jpg_bytes, true)) = decode_raw_stream_for_image(&doc, s) {
                let idx = artifacts.len();
                let fname = format!("image-{idx}.jpg");
                items_meta.push(json!({
                    "filename": fname,
                    "format": "jpeg",
                    "width": w,
                    "height": h,
                    "colorspace": cs_label,
                    "has_alpha": false,
                    "page": page_opt,
                    "bytes": jpg_bytes.len()
                }));
                artifacts.push(Artifact::new(fname, "image/jpeg", jpg_bytes));
                continue;
            }
        }

        if let Ok(img) = decode_pdf_image_to_dynamic(&doc, s) {
            let mut buf = Vec::new();
            if img
                .write_to(&mut Cursor::new(&mut buf), ::image::ImageFormat::Png)
                .is_ok()
            {
                let idx = artifacts.len();
                let fname = format!("image-{idx}.png");
                items_meta.push(json!({
                    "filename": fname,
                    "format": "png",
                    "width": img.width(),
                    "height": img.height(),
                    "colorspace": cs_label,
                    "has_alpha": has_smask,
                    "page": page_opt,
                    "bytes": buf.len()
                }));
                artifacts.push(Artifact::new(fname, "image/png", buf));
            }
        }
    }

    let count = artifacts.len();
    let final_artifacts = if as_zip && artifacts.len() > 1 {
        let zb = bundle_artifacts_zip(&artifacts)?;
        vec![Artifact::new("images.zip", "application/zip", zb)]
    } else {
        artifacts
    };

    Ok(ToolOutput {
        result: json!({"images": count, "items": items_meta}),
        artifacts: final_artifacts,
        warnings: vec![],
    })
}
