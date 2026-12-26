//! PDF inspection, compression, comparison, attachment, and viewer/studio tools:
//! `compress-pdf`, `count-pdf-pages`, `pdf-page-dimensions`, `pdf-version-checker`, `pdf-structure-inspector`,
//! `pdf-object-inspector`, `pdf-font-inspector`, `pdf-size-analyzer`, `pdf-color-inspector`,
//! `pdf-attachments`, `compare-pdf`, `pdf-toolkit`, `pdf-presenter`, `pdf-reader`.

use crate::common::*;
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use omni_utility_core::{Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{Cursor, Write as _};

use super::{
    crypto::{
        decode_pdf_text_string, encode_pdf_text_string, inspect_encryption, read_pdf_metadata,
    },
    deref_dict, effective_box, effective_rotate,
    font::extract_text_per_page,
    load_doc, merged_page_resources, name_opt, new_pdf, op_float, page_mediabox, page_numbers,
    pages::{
        append_imported, clone_page_fresh, import_page, insert_blank_page, set_page_order_safe,
    },
    render::{decode_pdf_image_to_dynamic, pdfium, render_pages},
    save, PT_TO_MM,
};

pub(crate) fn run_inspect(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "compress-pdf" => compress_pdf(input, opts),
        "count-pdf-pages" => count_pages(input, opts),
        "pdf-page-dimensions" => page_dimensions(input, opts),
        "pdf-version-checker" => pdf_version(input, opts),
        "pdf-structure-inspector" => pdf_structure(input, opts),
        "pdf-object-inspector" => inspect_objects(input, opts),
        "pdf-font-inspector" => inspect_fonts(input, opts),
        "pdf-size-analyzer" => analyze_size(input, opts),
        "pdf-color-inspector" => inspect_colors(input, opts),
        "pdf-attachments" => manage_attachments(input, opts),
        "compare-pdf" => compare_pdfs(input, opts),
        "pdf-toolkit" => studio_pdf(input, opts),
        "pdf-presenter" => present_pdf(input, opts),
        "pdf-reader" => view_pdf(input, opts),
        _ => Err(ToolError::new(ErrorCode::NotFound, "unknown inspect slug")),
    }
}

// =========================================================================
// compress-pdf: Real Image Re-compression + Downsampling + Prune
// =========================================================================

fn compress_pdf(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (mut doc, data, _) = load_doc(input, opts)?;
    let before = data.len();

    let level = str_field(input, &["level", "preset", "mode"]).unwrap_or("balanced");
    let (default_q, default_max_dim, default_gray) = match level {
        "light" => (84u64, 2400u64, false),
        "strong" | "maximum" | "max" => (55u64, 1200u64, false),
        _ => (72u64, 1600u64, false),
    };
    let quality = u64_or(input, "quality", default_q).clamp(15, 98) as u8;
    let max_dim = u64_or(
        input,
        "max_dimension",
        u64_or(input, "max_width", default_max_dim),
    )
    .clamp(64, 12000) as u32;
    let grayscale = bool_or(input, "grayscale", default_gray);
    let strip_meta = bool_or(input, "strip_metadata", false);

    if strip_meta {
        doc.trailer.remove(b"Info");
        if let Ok(cat) = doc.catalog_mut() {
            cat.remove(b"Metadata");
        }
    }

    // Collect SMask references so we keep alpha masks separate and downsample them synchronously.
    let mut smask_targets: HashMap<ObjectId, (u32, u32)> = HashMap::new();
    let obj_ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
    for &id in &obj_ids {
        if let Ok(Object::Stream(s)) = doc.get_object(id) {
            if s.dict.get(b"Subtype").ok().and_then(name_opt) == Some("Image") {
                if let Ok(sm_id) = s.dict.get(b"SMask").and_then(Object::as_reference) {
                    smask_targets.insert(sm_id, (0, 0));
                }
            }
        }
    }

    let doc_snapshot = doc.clone();
    let mut images_recompressed = 0usize;

    for id in &obj_ids {
        if smask_targets.contains_key(id) {
            continue;
        }
        let Ok(Object::Stream(s)) = doc_snapshot.get_object(*id) else {
            continue;
        };
        if s.dict.get(b"Subtype").ok().and_then(name_opt) != Some("Image") {
            continue;
        }
        if s.dict.get(b"ImageMask").ok().and_then(|o| o.as_bool().ok()) == Some(true) {
            continue;
        }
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
        if w < 16 || h < 16 {
            continue;
        }

        // Decode pixel image without blending SMask into RGB (strip SMask temporarily from snapshot copy).
        let mut s_no_smask = s.clone();
        let smask_ref = s_no_smask
            .dict
            .remove(b"SMask")
            .and_then(|o| o.as_reference().ok());
        let Ok(mut img) = decode_pdf_image_to_dynamic(&doc_snapshot, &s_no_smask) else {
            continue;
        };

        let needs_resize = w > max_dim || h > max_dim;
        if needs_resize {
            img = img.resize(max_dim, max_dim, ::image::imageops::FilterType::Triangle);
        }
        let (nw, nh) = (img.width().max(1), img.height().max(1));

        let mut jpg_buf = Vec::new();
        let target_cs = if grayscale {
            let luma = img.to_luma8();
            let mut enc =
                ::image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg_buf, quality);
            if enc
                .encode(luma.as_raw(), nw, nh, ::image::ExtendedColorType::L8)
                .is_err()
            {
                continue;
            }
            "DeviceGray"
        } else {
            let rgb = img.to_rgb8();
            let mut enc =
                ::image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg_buf, quality);
            if enc
                .encode(rgb.as_raw(), nw, nh, ::image::ExtendedColorType::Rgb8)
                .is_err()
            {
                continue;
            }
            "DeviceRGB"
        };

        if needs_resize || jpg_buf.len() < s.content.len() {
            if let Ok(Object::Stream(dst)) = doc.get_object_mut(*id) {
                dst.dict.set("Filter", "DCTDecode");
                dst.dict.set("Width", nw as i64);
                dst.dict.set("Height", nh as i64);
                dst.dict.set("ColorSpace", target_cs);
                dst.dict.set("BitsPerComponent", 8);
                dst.dict.remove(b"DecodeParms");
                dst.dict.remove(b"Decode");
                dst.set_content(jpg_buf);
                images_recompressed += 1;
                if let Some(sm_id) = smask_ref {
                    if needs_resize {
                        smask_targets.insert(sm_id, (nw, nh));
                    }
                }
            }
        }
    }

    // Downsample / recompress any SMask streams linked to downsampled images.
    for (sm_id, (tw, th)) in smask_targets {
        if tw == 0 || th == 0 {
            continue;
        }
        if let Ok(Object::Stream(sm)) = doc_snapshot.get_object(sm_id) {
            if let Ok(sm_img) = decode_pdf_image_to_dynamic(&doc_snapshot, sm) {
                let resized = sm_img
                    .resize_exact(tw, th, ::image::imageops::FilterType::Triangle)
                    .to_luma8();
                if let Ok(Object::Stream(dst_sm)) = doc.get_object_mut(sm_id) {
                    dst_sm.dict.remove(b"Filter");
                    dst_sm.dict.remove(b"DecodeParms");
                    dst_sm.dict.set("Width", tw as i64);
                    dst_sm.dict.set("Height", th as i64);
                    dst_sm.dict.set("ColorSpace", "DeviceGray");
                    dst_sm.dict.set("BitsPerComponent", 8);
                    dst_sm.set_content(resized.into_raw());
                    let _ = dst_sm.compress();
                }
            }
        }
    }

    doc.delete_zero_length_streams();
    doc.compress();
    let bytes = save(&mut doc)?;
    let after = bytes.len();
    let ratio = if before > 0 {
        ((after as f64 / before as f64) * 1000.0).round() / 1000.0
    } else {
        1.0
    };
    let saved_pct = if before > 0 {
        (((before as f64 - after as f64) / before as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };

    Ok(ToolOutput {
        result: json!({
            "before": before,
            "after": after,
            "before_bytes": before,
            "after_bytes": after,
            "ratio": ratio,
            "saved_bytes": before.saturating_sub(after),
            "saved_percent": saved_pct,
            "images_recompressed": images_recompressed,
            "level": level,
            "quality": quality,
        }),
        artifacts: vec![Artifact::new("compressed.pdf", "application/pdf", bytes)],
        warnings: vec![],
    })
}

// =========================================================================
// count-pdf-pages, pdf-page-dimensions, pdf-version-checker
// =========================================================================

fn count_pages(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    if let Some(files) = input.get("files").and_then(Value::as_array) {
        if !files.is_empty() {
            let mut rows = Vec::new();
            let mut total_pages = 0usize;
            let mut total_bytes = 0usize;
            let mut csv_lines = vec!["file,pages,bytes".to_owned()];
            for (idx, item) in files.iter().enumerate() {
                let name = str_field(item, &["name", "filename"])
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| format!("file-{}.pdf", idx + 1));
                let data = bytes(item, opts)?;
                let mut doc = Document::load_mem(&data)
                    .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                if doc.trailer.get(b"Encrypt").is_ok() {
                    if let Some(pw) =
                        str_field(item, &["password"]).or_else(|| str_field(input, &["password"]))
                    {
                        let _ = super::crypto::decrypt_document(&mut doc, pw);
                    } else {
                        let _ = super::crypto::decrypt_document(&mut doc, "");
                    }
                }
                let p = doc.get_pages().len();
                total_pages += p;
                total_bytes += data.len();
                csv_lines.push(format!("{},{p},{}", name.replace(',', "_"), data.len()));
                rows.push(json!({"name": name, "pages": p, "bytes": data.len()}));
            }
            return Ok(ToolOutput::json(json!({
                "files": rows,
                "total_pages": total_pages,
                "total_bytes": total_bytes,
                "csv": csv_lines.join("\n"),
            })));
        }
    }

    let data = bytes(input, opts)?;
    let mut doc = Document::load_mem(&data)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("invalid PDF: {e}")))?;
    if doc.trailer.get(b"Encrypt").is_ok() {
        if let Some(pw) = str_field(input, &["password", "old_password"]) {
            super::crypto::decrypt_document(&mut doc, pw)?;
        } else {
            let _ = super::crypto::decrypt_document(&mut doc, "");
        }
    }
    let pages = doc.get_pages().len();
    Ok(ToolOutput::json(
        json!({"pages": pages, "bytes": data.len()}),
    ))
}

fn classify_paper_size(w_pt: f32, h_pt: f32) -> &'static str {
    let (s, l) = (w_pt.min(h_pt), w_pt.max(h_pt));
    let near = |a: f32, b: f32, ta: f32, tb: f32| (a - ta).abs() <= 6.0 && (b - tb).abs() <= 6.0;
    if near(s, l, 595.28, 841.89) {
        "A4"
    } else if near(s, l, 841.89, 1190.55) {
        "A3"
    } else if near(s, l, 419.53, 595.28) {
        "A5"
    } else if near(s, l, 498.90, 708.66) {
        "B5"
    } else if near(s, l, 612.0, 792.0) {
        "Letter"
    } else if near(s, l, 612.0, 1008.0) {
        "Legal"
    } else if near(s, l, 792.0, 1224.0) {
        "Tabloid"
    } else {
        "Custom"
    }
}

fn page_dimensions(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (doc, _, _) = load_doc(input, opts)?;
    let mut pages = Vec::new();
    let mut summary: BTreeMap<String, usize> = BTreeMap::new();

    for (n, id) in doc.get_pages() {
        let mb = page_mediabox(&doc, id, 595.28, 841.89);
        let cb = effective_box(&doc, id, 595.28, 841.89);
        let rot = effective_rotate(&doc, id);
        let raw_w = (cb[2] - cb[0]).abs();
        let raw_h = (cb[3] - cb[1]).abs();
        let (w, h) = if rot == 90 || rot == 270 {
            (raw_h, raw_w)
        } else {
            (raw_w, raw_h)
        };
        let paper = classify_paper_size(w, h);
        let orient = if (w - h).abs() < 1.0 {
            "square"
        } else if w > h {
            "landscape"
        } else {
            "portrait"
        };
        let label = format!("{paper} ({orient})");
        *summary.entry(label).or_default() += 1;
        let round2 = |v: f32| (f64::from(v) * 100.0).round() / 100.0;
        pages.push(json!({
            "page": n,
            "width": round2(w),
            "height": round2(h),
            "width_mm": round2(w * PT_TO_MM),
            "height_mm": round2(h * PT_TO_MM),
            "width_in": round2(w / 72.0),
            "height_in": round2(h / 72.0),
            "paper_size": paper,
            "orientation": orient,
            "rotate": rot,
            "media_box": mb,
            "crop_box": cb,
        }));
    }
    Ok(ToolOutput::json(json!({
        "pages": pages,
        "count": pages.len(),
        "summary": summary,
    })))
}

fn read_raw_pdf_header_version(data: &[u8]) -> Option<String> {
    let head = String::from_utf8_lossy(&data[..data.len().min(64)]);
    let pos = head.find("%PDF-")?;
    let ver_part = &head[pos + 5..];
    let ver: String = ver_part
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if ver.is_empty() {
        None
    } else {
        Some(ver)
    }
}

fn extract_catalog_xmp(doc: &Document) -> Option<String> {
    let cat = doc.catalog().ok()?;
    let mid = cat
        .get(b"Metadata")
        .ok()
        .and_then(|o| o.as_reference().ok())?;
    let Ok(Object::Stream(s)) = doc.get_object(mid) else {
        return None;
    };
    let bytes = s
        .decompressed_content()
        .unwrap_or_else(|_| s.content.clone());
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn pdf_version(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let data = bytes(input, opts)?;
    let mut doc = Document::load_mem(&data)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("invalid PDF: {e}")))?;

    let enc_info = inspect_encryption(&doc);
    if enc_info.is_some() {
        if let Some(pw) = str_field(input, &["password", "old_password"]) {
            super::crypto::decrypt_document(&mut doc, pw)?;
        } else {
            let _ = super::crypto::decrypt_document(&mut doc, "");
        }
    }

    let header_ver = read_raw_pdf_header_version(&data).unwrap_or_else(|| doc.version.clone());
    let catalog_ver = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"Version").ok())
        .and_then(name_opt)
        .map(ToOwned::to_owned);
    let effective_ver = catalog_ver.clone().unwrap_or_else(|| header_ver.clone());

    let head_chunk = String::from_utf8_lossy(&data[..data.len().min(4096)]);
    let linearized = head_chunk.contains("/Linearized");

    let xmp = extract_catalog_xmp(&doc);
    let pdfa = xmp.as_deref().and_then(|x| {
        let part_pos = x.find("pdfaid:part")?;
        let slice = &x[part_pos..x.len().min(part_pos + 160)];
        let part: String = slice
            .chars()
            .filter(|c| c.is_ascii_digit())
            .take(1)
            .collect();
        if part.is_empty() {
            return None;
        }
        let conf = x.find("pdfaid:conformance").and_then(|cp| {
            let sub = &x[cp..x.len().min(cp + 80)];
            sub.split(['>', '"', '\''])
                .find(|t| matches!(t.trim(), "A" | "B" | "U"))
                .map(|t| t.trim().to_owned())
        });
        Some(format!("PDF/A-{part}{}", conf.unwrap_or_default()))
    });

    let metadata = read_pdf_metadata(&doc);
    let pdfx = metadata.get("GTS_PDFXVersion").cloned();
    let tagged = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"MarkInfo").ok())
        .and_then(|o| deref_dict(&doc, o))
        .and_then(|d| d.get(b"Marked").ok())
        .and_then(|o| o.as_bool().ok())
        .unwrap_or(false);
    let has_acroform = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"AcroForm").ok())
        .is_some();
    let has_js = doc_has_javascript(&doc);
    let eof_count = data.windows(5).filter(|w| *w == b"%%EOF").count();

    let acrobat_compat = match effective_ver.as_str() {
        "1.0" | "1.1" | "1.2" => "Acrobat 3+",
        "1.3" => "Acrobat 4+",
        "1.4" => "Acrobat 5+",
        "1.5" => "Acrobat 6+",
        "1.6" => "Acrobat 7+",
        "1.7" => "Acrobat 8+",
        _ if effective_ver.starts_with("2.") => "PDF 2.0",
        _ => "PDF Compatible",
    };

    let enc_alg = enc_info.as_ref().map(|e| e.algorithm.clone());
    let enc_v = enc_info.as_ref().map(|e| e.v);
    let enc_r = enc_info.as_ref().map(|e| e.r);
    let enc_bits = enc_info.as_ref().map(|e| e.key_bits);

    Ok(ToolOutput::json(json!({
        "version": effective_ver,
        "header_version": header_ver,
        "catalog_version": catalog_ver,
        "pdfa": pdfa,
        "pdfx": pdfx,
        "linearized": linearized,
        "encrypted": enc_info.is_some(),
        "encryption_algorithm": enc_alg,
        "encryption_version": enc_v,
        "encryption_revision": enc_r,
        "encryption_key_bits": enc_bits,
        "tagged": tagged,
        "has_acroform": has_acroform,
        "has_javascript": has_js,
        "incremental_updates": eof_count.saturating_sub(1),
        "acrobat_compat": acrobat_compat,
    })))
}

fn doc_has_javascript(doc: &Document) -> bool {
    for obj in doc.objects.values() {
        if let Object::Dictionary(d) = obj {
            if d.get(b"S").ok().and_then(name_opt) == Some("JavaScript")
                || d.has(b"JS")
                || d.has(b"JavaScript")
            {
                return true;
            }
        }
    }
    false
}

// =========================================================================
// pdf-structure-inspector & pdf-object-inspector
// =========================================================================

pub(crate) fn extract_outline_tree(doc: &Document) -> Vec<Value> {
    let Ok(cat) = doc.catalog() else {
        return Vec::new();
    };
    let Ok(out_id) = cat.get(b"Outlines").and_then(Object::as_reference) else {
        return Vec::new();
    };
    let Ok(out_d) = doc.get_dictionary(out_id) else {
        return Vec::new();
    };
    let Ok(first_id) = out_d.get(b"First").and_then(Object::as_reference) else {
        return Vec::new();
    };
    let mut id_to_page: HashMap<ObjectId, u32> = HashMap::new();
    for (n, pid) in doc.get_pages() {
        id_to_page.insert(pid, n);
    }
    let mut visited = HashSet::new();

    fn walk(
        doc: &Document,
        start: ObjectId,
        id_to_page: &HashMap<ObjectId, u32>,
        visited: &mut HashSet<ObjectId>,
        depth: usize,
    ) -> Vec<Value> {
        if depth > 24 {
            return Vec::new();
        }
        let mut nodes = Vec::new();
        let mut cur = Some(start);
        while let Some(id) = cur {
            if !visited.insert(id) || nodes.len() >= 500 {
                break;
            }
            let Ok(d) = doc.get_dictionary(id) else {
                break;
            };
            let title = d
                .get(b"Title")
                .ok()
                .and_then(|o| o.as_str().ok())
                .map(decode_pdf_text_string)
                .unwrap_or_default();
            let page = d
                .get(b"Dest")
                .ok()
                .and_then(|o| match o {
                    Object::Array(a) => a.first(),
                    Object::Reference(rid) => doc
                        .get_object(*rid)
                        .ok()
                        .and_then(|x| x.as_array().ok())
                        .and_then(|a| a.first()),
                    _ => None,
                })
                .and_then(|f| match f {
                    Object::Reference(pid) => id_to_page.get(pid).copied(),
                    Object::Integer(idx) => Some((*idx + 1) as u32),
                    _ => None,
                });
            let children = d
                .get(b"First")
                .ok()
                .and_then(|o| o.as_reference().ok())
                .map(|fid| walk(doc, fid, id_to_page, visited, depth + 1))
                .unwrap_or_default();
            nodes.push(json!({
                "title": title,
                "page": page,
                "children": children,
            }));
            cur = d.get(b"Next").ok().and_then(|o| o.as_reference().ok());
        }
        nodes
    }

    walk(doc, first_id, &id_to_page, &mut visited, 0)
}

fn count_outline_nodes(nodes: &[Value]) -> usize {
    nodes
        .iter()
        .map(|n| {
            1 + n
                .get("children")
                .and_then(Value::as_array)
                .map(|c| count_outline_nodes(c))
                .unwrap_or(0)
        })
        .sum()
}

fn pdf_structure(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (doc, data, was_enc) = load_doc(input, opts)?;
    let mut types: BTreeMap<String, usize> = BTreeMap::new();
    let mut annots_count = 0usize;
    let mut images_count = 0usize;
    let mut forms_count = 0usize;
    let mut fonts_count = 0usize;
    let mut attachments_count = 0usize;

    for obj in doc.objects.values() {
        let key = match obj {
            Object::Dictionary(d) => {
                match d.get(b"Type").ok().and_then(name_opt) {
                    Some("Annot") => annots_count += 1,
                    Some("Font") => fonts_count += 1,
                    Some("Filespec") => attachments_count += 1,
                    _ => {}
                }
                "dict"
            }
            Object::Stream(s) => {
                match s.dict.get(b"Subtype").ok().and_then(name_opt) {
                    Some("Image") => images_count += 1,
                    Some("Form") => forms_count += 1,
                    _ => {}
                }
                "stream"
            }
            Object::Array(_) => "array",
            Object::String(_, _) => "string",
            Object::Name(_) => "name",
            Object::Integer(_) | Object::Real(_) => "number",
            Object::Boolean(_) => "bool",
            Object::Null => "null",
            _ => "other",
        };
        *types.entry(key.to_owned()).or_default() += 1;
    }

    let outlines = extract_outline_tree(&doc);
    let outlines_count = count_outline_nodes(&outlines);

    let mut form_fields = Vec::new();
    let has_acroform = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"AcroForm").ok())
        .is_some();
    if let Some(af) = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"AcroForm").ok())
        .and_then(|o| deref_dict(&doc, o))
    {
        if let Some(fields) = af.get(b"Fields").ok().and_then(|o| o.as_array().ok()) {
            for f in fields {
                if let Some(fd) = deref_dict(&doc, f) {
                    let fname = fd
                        .get(b"T")
                        .ok()
                        .and_then(|o| o.as_str().ok())
                        .map(decode_pdf_text_string)
                        .unwrap_or_default();
                    let ftype = fd.get(b"FT").ok().and_then(name_opt).unwrap_or("Unknown");
                    form_fields.push(json!({"name": fname, "type": ftype}));
                }
            }
        }
    }

    let mut layers = Vec::new();
    if let Some(ocp) = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"OCProperties").ok())
        .and_then(|o| deref_dict(&doc, o))
    {
        if let Some(ocgs) = ocp.get(b"OCGs").ok().and_then(|o| o.as_array().ok()) {
            for o in ocgs {
                if let Some(od) = deref_dict(&doc, o) {
                    if let Some(nm) = od.get(b"Name").ok().and_then(|x| x.as_str().ok()) {
                        layers.push(decode_pdf_text_string(nm));
                    }
                }
            }
        }
    }

    let has_metadata = doc.trailer.get(b"Info").is_ok()
        || doc
            .catalog()
            .ok()
            .and_then(|c| c.get(b"Metadata").ok())
            .is_some();

    Ok(ToolOutput::json(json!({
        "pages": doc.get_pages().len(),
        "objects": doc.objects.len(),
        "version": doc.version,
        "bytes": data.len(),
        "types": types,
        "outlines_count": outlines_count,
        "outlines": outlines,
        "annotations_count": annots_count,
        "has_acroform": has_acroform,
        "form_fields": form_fields,
        "layers": layers,
        "fonts_count": fonts_count,
        "images_count": images_count,
        "form_xobjects_count": forms_count,
        "attachments_count": attachments_count,
        "has_metadata": has_metadata,
        "has_javascript": doc_has_javascript(&doc),
        "was_encrypted": was_enc,
    })))
}

fn object_to_preview(obj: &Object, depth: usize) -> Value {
    if depth > 4 {
        return json!("...");
    }
    match obj {
        Object::Null => Value::Null,
        Object::Boolean(b) => json!(b),
        Object::Integer(i) => json!(i),
        Object::Real(r) => json!(r),
        Object::Name(n) => json!(format!("/{}", String::from_utf8_lossy(n))),
        Object::String(b, _) => json!(decode_pdf_text_string(b)),
        Object::Reference(id) => json!(format!("{} {} R", id.0, id.1)),
        Object::Array(a) => {
            json!(a
                .iter()
                .take(32)
                .map(|x| object_to_preview(x, depth + 1))
                .collect::<Vec<_>>())
        }
        Object::Dictionary(d) => {
            let mut m = serde_json::Map::new();
            for (k, v) in d.iter().take(40) {
                m.insert(
                    String::from_utf8_lossy(k).into_owned(),
                    object_to_preview(v, depth + 1),
                );
            }
            Value::Object(m)
        }
        Object::Stream(s) => json!({
            "dict": object_to_preview(&Object::Dictionary(s.dict.clone()), depth + 1),
            "compressed_bytes": s.content.len(),
        }),
    }
}

fn parse_object_id_param(input: &Value) -> Option<ObjectId> {
    if let Some(n) = input.get("object_id").and_then(Value::as_u64) {
        return Some((n as u32, 0));
    }
    if let Some(s) = input.get("object_id").and_then(Value::as_str) {
        let mut parts = s.split_whitespace();
        let num = parts.next()?.parse::<u32>().ok()?;
        let gen = parts
            .next()
            .and_then(|g| g.parse::<u16>().ok())
            .unwrap_or(0);
        return Some((num, gen));
    }
    if let Some(arr) = input.get("object_id").and_then(Value::as_array) {
        if let Some(num) = arr.first().and_then(Value::as_u64) {
            let gen = arr.get(1).and_then(Value::as_u64).unwrap_or(0) as u16;
            return Some((num as u32, gen));
        }
    }
    None
}

fn inspect_objects(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (doc, data, _) = load_doc(input, opts)?;
    if let Some(oid) = parse_object_id_param(input) {
        let obj = doc
            .get_object(oid)
            .map_err(|_| ToolError::field("object_id", "PDF object not found"))?;
        let decompress = bool_or(input, "decompress", true);
        let mut detail = json!({
            "id": format!("{} {}", oid.0, oid.1),
            "value": object_to_preview(obj, 0),
        });
        if let Object::Stream(s) = obj {
            if decompress {
                let raw = s
                    .decompressed_content()
                    .unwrap_or_else(|_| s.content.clone());
                let preview = String::from_utf8_lossy(&raw[..raw.len().min(8192)]).into_owned();
                detail["stream_decompressed_bytes"] = json!(raw.len());
                detail["stream_preview"] = json!(preview);
            }
        }
        return Ok(ToolOutput::json(detail));
    }

    let filter = str_field(input, &["filter_type", "type"]).map(str::to_ascii_lowercase);
    let limit = u64_or(input, "limit", 50).clamp(1, 500) as usize;
    let offset = u64_or(input, "offset", 0) as usize;

    let mut types: BTreeMap<String, usize> = BTreeMap::new();
    let mut items = Vec::new();
    let mut matched_idx = 0usize;

    for (&id, obj) in &doc.objects {
        let (kind, subtype, stream_len, keys) = match obj {
            Object::Dictionary(d) => {
                let t = d
                    .get(b"Type")
                    .ok()
                    .and_then(name_opt)
                    .map(ToOwned::to_owned);
                let st = d
                    .get(b"Subtype")
                    .ok()
                    .and_then(name_opt)
                    .map(ToOwned::to_owned);
                let ks: Vec<String> = d
                    .iter()
                    .map(|(k, _)| String::from_utf8_lossy(k).into_owned())
                    .collect();
                *types.entry("dict".to_owned()).or_default() += 1;
                ("dict", t.or(st), None, ks)
            }
            Object::Stream(s) => {
                let t = s
                    .dict
                    .get(b"Type")
                    .ok()
                    .and_then(name_opt)
                    .map(ToOwned::to_owned);
                let st = s
                    .dict
                    .get(b"Subtype")
                    .ok()
                    .and_then(name_opt)
                    .map(ToOwned::to_owned);
                let ks: Vec<String> = s
                    .dict
                    .iter()
                    .map(|(k, _)| String::from_utf8_lossy(k).into_owned())
                    .collect();
                *types.entry("stream".to_owned()).or_default() += 1;
                ("stream", st.or(t), Some(s.content.len()), ks)
            }
            Object::Array(_) => {
                *types.entry("array".to_owned()).or_default() += 1;
                ("array", None, None, Vec::new())
            }
            _ => {
                *types.entry("primitive".to_owned()).or_default() += 1;
                ("primitive", None, None, Vec::new())
            }
        };

        let matches_filter = match filter.as_deref() {
            None => true,
            Some("dict") => kind == "dict",
            Some("stream") => kind == "stream",
            Some(f) => subtype
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case(f)),
        };
        if matches_filter {
            if matched_idx >= offset && items.len() < limit {
                items.push(json!({
                    "id": format!("{} {}", id.0, id.1),
                    "kind": kind,
                    "subtype": subtype,
                    "stream_bytes": stream_len,
                    "keys": keys,
                }));
            }
            matched_idx += 1;
        }
    }

    Ok(ToolOutput::json(json!({
        "pages": doc.get_pages().len(),
        "objects": doc.objects.len(),
        "types": types,
        "version": doc.version,
        "bytes": data.len(),
        "total_matched": matched_idx,
        "items": items,
        "security_flags": {
            "has_javascript": doc_has_javascript(&doc),
            "encrypted": doc.trailer.get(b"Encrypt").is_ok(),
        },
    })))
}

// =========================================================================
// pdf-font-inspector: Inline + Indirect + Form XObject Font Audit + Embedded Check
// =========================================================================

fn check_font_embedded(doc: &Document, font_dict: &lopdf::Dictionary) -> (bool, Option<String>) {
    let inspect_desc = |fd: &lopdf::Dictionary| -> Option<String> {
        if fd.has(b"FontFile") {
            Some("Type1".to_owned())
        } else if fd.has(b"FontFile2") {
            Some("TrueType".to_owned())
        } else if fd.has(b"FontFile3") {
            Some("CFF/OpenType".to_owned())
        } else {
            None
        }
    };
    if let Some(desc) = font_dict
        .get(b"FontDescriptor")
        .ok()
        .and_then(|o| deref_dict(doc, o))
    {
        if let Some(kind) = inspect_desc(desc) {
            return (true, Some(kind));
        }
    }
    if let Ok(arr) = font_dict.get(b"DescendantFonts").and_then(Object::as_array) {
        for item in arr {
            if let Some(cid_font) = deref_dict(doc, item) {
                if let Some(desc) = cid_font
                    .get(b"FontDescriptor")
                    .ok()
                    .and_then(|o| deref_dict(doc, o))
                {
                    if let Some(kind) = inspect_desc(desc) {
                        return (true, Some(kind));
                    }
                }
            }
        }
    }
    (false, None)
}

fn inspect_fonts(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (doc, _, _) = load_doc(input, opts)?;
    #[derive(Default)]
    struct FontRec {
        names: BTreeSet<String>,
        base: String,
        subtype: String,
        encoding: String,
        embedded: bool,
        font_file_kind: Option<String>,
        has_tounicode: bool,
        subset: bool,
        pages: BTreeSet<u32>,
    }
    let mut records: BTreeMap<String, FontRec> = BTreeMap::new();

    let mut visit_res = |res: &lopdf::Dictionary, pno: u32| {
        let Some(fonts) = res.get(b"Font").ok().and_then(|o| deref_dict(&doc, o)) else {
            return;
        };
        for (name_bytes, obj) in fonts.iter() {
            let Some(fd) = deref_dict(&doc, obj) else {
                continue;
            };
            let res_name = String::from_utf8_lossy(name_bytes).into_owned();
            let base = fd
                .get(b"BaseFont")
                .ok()
                .and_then(name_opt)
                .unwrap_or("?")
                .to_owned();
            let subtype = fd
                .get(b"Subtype")
                .ok()
                .and_then(name_opt)
                .unwrap_or("?")
                .to_owned();
            let encoding = match fd.get(b"Encoding").ok() {
                Some(Object::Name(n)) => String::from_utf8_lossy(n).into_owned(),
                Some(Object::Dictionary(_)) | Some(Object::Reference(_))
                    if fd
                        .get(b"Encoding")
                        .ok()
                        .and_then(|o| deref_dict(&doc, o))
                        .is_some() =>
                {
                    fd.get(b"Encoding")
                        .ok()
                        .and_then(|o| deref_dict(&doc, o))
                        .and_then(|d| d.get(b"BaseEncoding").ok())
                        .and_then(name_opt)
                        .unwrap_or("Custom")
                        .to_owned()
                }
                _ => "Implicit".to_owned(),
            };
            let (embedded, ff_kind) = check_font_embedded(&doc, fd);
            let has_tounicode = fd.has(b"ToUnicode");
            let subset = base.len() > 7 && base.as_bytes()[6] == b'+';

            let key = format!("{base}|{subtype}|{embedded}|{encoding}");
            let rec = records.entry(key).or_default();
            rec.names.insert(res_name);
            rec.base = base;
            rec.subtype = subtype;
            rec.encoding = encoding;
            rec.embedded |= embedded;
            if rec.font_file_kind.is_none() {
                rec.font_file_kind = ff_kind;
            }
            rec.has_tounicode |= has_tounicode;
            rec.subset |= subset;
            rec.pages.insert(pno);
        }
    };

    for (pno, pid) in doc.get_pages() {
        let res = merged_page_resources(&doc, pid);
        visit_res(&res, pno);
        // Also check Form XObjects referenced by this page.
        if let Some(xobjs) = res.get(b"XObject").ok().and_then(|o| deref_dict(&doc, o)) {
            for (_, v) in xobjs.iter() {
                if let Ok(xid) = v.as_reference() {
                    if let Ok(Object::Stream(s)) = doc.get_object(xid) {
                        if s.dict.get(b"Subtype").ok().and_then(name_opt) == Some("Form") {
                            if let Some(sub_res) = s
                                .dict
                                .get(b"Resources")
                                .ok()
                                .and_then(|o| deref_dict(&doc, o))
                            {
                                visit_res(sub_res, pno);
                            }
                        }
                    }
                }
            }
        }
    }

    let fonts: Vec<Value> = records
        .into_values()
        .map(|r| {
            json!({
                "name": r.names.iter().next().cloned().unwrap_or_default(),
                "resource_names": r.names.into_iter().collect::<Vec<_>>(),
                "base": r.base,
                "subtype": r.subtype,
                "encoding": r.encoding,
                "embedded": r.embedded,
                "font_file": r.font_file_kind,
                "has_tounicode": r.has_tounicode,
                "subset": r.subset,
                "pages": r.pages.into_iter().collect::<Vec<_>>(),
            })
        })
        .collect();
    let embedded_count = fonts.iter().filter(|f| f["embedded"] == true).count();
    Ok(ToolOutput::json(json!({
        "fonts": fonts,
        "count": fonts.len(),
        "embedded_count": embedded_count,
        "unembedded_count": fonts.len() - embedded_count,
    })))
}

// =========================================================================
// pdf-size-analyzer
// =========================================================================

fn analyze_size(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (doc, data, _) = load_doc(input, opts)?;
    let mut page_content_ids = HashSet::new();
    for pid in doc.get_pages().values() {
        for cid in doc.get_page_contents(*pid) {
            page_content_ids.insert(cid);
        }
    }
    let mut font_related_ids = HashSet::new();
    for obj in doc.objects.values() {
        if let Object::Dictionary(d) = obj {
            let t = d.get(b"Type").ok().and_then(name_opt);
            if t == Some("Font") || t == Some("FontDescriptor") {
                for key in [
                    b"FontFile".as_slice(),
                    b"FontFile2",
                    b"FontFile3",
                    b"ToUnicode",
                    b"FontDescriptor",
                ] {
                    if let Ok(r) = d.get(key).and_then(Object::as_reference) {
                        font_related_ids.insert(r);
                    }
                }
                if let Ok(arr) = d.get(b"DescendantFonts").and_then(Object::as_array) {
                    for x in arr {
                        if let Ok(r) = x.as_reference() {
                            font_related_ids.insert(r);
                        }
                    }
                }
            }
        }
    }

    let mut images = 0usize;
    let mut fonts = 0usize;
    let mut page_contents = 0usize;
    let mut form_xobjects = 0usize;
    let mut attachments = 0usize;
    let mut metadata = 0usize;
    let mut other_streams = 0usize;
    let mut other_objects = 0usize;
    let mut stream_bytes = 0usize;
    let mut largest: Vec<(usize, String, String)> = Vec::new();

    for (&id, obj) in &doc.objects {
        match obj {
            Object::Stream(s) => {
                let len = s.content.len();
                stream_bytes += len;
                let st = s.dict.get(b"Subtype").ok().and_then(name_opt);
                let tp = s.dict.get(b"Type").ok().and_then(name_opt);
                let cat = if st == Some("Image") {
                    images += len;
                    "images"
                } else if st == Some("Form") {
                    form_xobjects += len;
                    "form_xobjects"
                } else if tp == Some("EmbeddedFile") {
                    attachments += len;
                    "attachments"
                } else if tp == Some("Metadata") {
                    metadata += len;
                    "metadata"
                } else if font_related_ids.contains(&id) || s.dict.has(b"Length1") {
                    fonts += len;
                    "fonts"
                } else if page_content_ids.contains(&id) {
                    page_contents += len;
                    "page_contents"
                } else {
                    other_streams += len;
                    "other_streams"
                };
                largest.push((len, format!("{} {}", id.0, id.1), cat.to_owned()));
            }
            Object::Dictionary(d) => {
                let est = d.len() * 24;
                if d.get(b"Type").ok().and_then(name_opt) == Some("Font")
                    || font_related_ids.contains(&id)
                {
                    fonts += est;
                } else {
                    other_objects += est;
                }
            }
            _ => {
                other_objects += 16;
            }
        }
    }

    largest.sort_by_key(|item| std::cmp::Reverse(item.0));
    let top_objects: Vec<Value> = largest
        .into_iter()
        .take(10)
        .map(|(b, id, cat)| json!({"object": id, "category": cat, "bytes": b}))
        .collect();

    let total = data.len().max(1);
    let pct = |v: usize| ((v as f64 / total as f64) * 1000.0).round() / 10.0;
    let xref_overhead = data.len().saturating_sub(stream_bytes + other_objects);

    let mut recs = Vec::new();
    if images * 2 > total {
        recs.push(
            "Images account for over 50% of file size — use `compress-pdf` to optimize them"
                .to_owned(),
        );
    }
    if fonts * 2 > total {
        recs.push(
            "Embedded fonts take a large share of file size — subsetting fonts can reduce size"
                .to_owned(),
        );
    }
    if metadata > 32 * 1024 {
        recs.push("XMP metadata is large — use `remove-pdf-metadata` to strip it".to_owned());
    }

    Ok(ToolOutput::json(json!({
        "bytes": data.len(),
        "stream_bytes": stream_bytes,
        "overhead": data.len().saturating_sub(stream_bytes),
        "objects": doc.objects.len(),
        "breakdown": {
            "images": {"bytes": images, "percent": pct(images)},
            "fonts": {"bytes": fonts, "percent": pct(fonts)},
            "page_contents": {"bytes": page_contents, "percent": pct(page_contents)},
            "form_xobjects": {"bytes": form_xobjects, "percent": pct(form_xobjects)},
            "attachments": {"bytes": attachments, "percent": pct(attachments)},
            "metadata": {"bytes": metadata, "percent": pct(metadata)},
            "other_streams": {"bytes": other_streams, "percent": pct(other_streams)},
            "other_objects": {"bytes": other_objects, "percent": pct(other_objects)},
            "xref_overhead": {"bytes": xref_overhead, "percent": pct(xref_overhead)},
        },
        "top_objects": top_objects,
        "recommendations": recs,
    })))
}

// =========================================================================
// pdf-color-inspector
// =========================================================================

fn collect_color_spaces_from_dict(
    doc: &Document,
    dict: &lopdf::Dictionary,
    out: &mut BTreeSet<String>,
    visited_forms: &mut HashSet<ObjectId>,
) {
    if let Some(cs_dict) = dict
        .get(b"ColorSpace")
        .ok()
        .and_then(|o| deref_dict(doc, o))
    {
        for (_, obj) in cs_dict.iter() {
            match obj {
                Object::Name(n) => {
                    out.insert(String::from_utf8_lossy(n).into_owned());
                }
                Object::Array(arr) => {
                    if let Some(first) = arr.first().and_then(name_opt) {
                        out.insert(first.to_owned());
                    }
                }
                Object::Reference(id) => {
                    if let Ok(target) = doc.get_object(*id) {
                        match target {
                            Object::Name(n) => {
                                out.insert(String::from_utf8_lossy(n).into_owned());
                            }
                            Object::Array(arr) => {
                                if let Some(first) = arr.first().and_then(name_opt) {
                                    out.insert(first.to_owned());
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if let Some(xobjs) = dict.get(b"XObject").ok().and_then(|o| deref_dict(doc, o)) {
        for (_, obj) in xobjs.iter() {
            if let Ok(xid) = obj.as_reference() {
                if let Ok(Object::Stream(s)) = doc.get_object(xid) {
                    if s.dict.get(b"Subtype").ok().and_then(name_opt) == Some("Form") {
                        if visited_forms.insert(xid) {
                            if let Some(sub_res) = s
                                .dict
                                .get(b"Resources")
                                .ok()
                                .and_then(|o| deref_dict(doc, o))
                            {
                                collect_color_spaces_from_dict(doc, sub_res, out, visited_forms);
                            }
                        }
                    } else if let Ok(cs) = s.dict.get(b"ColorSpace") {
                        match cs {
                            Object::Name(n) => {
                                out.insert(String::from_utf8_lossy(n).into_owned());
                            }
                            Object::Array(arr) => {
                                if let Some(first) = arr.first().and_then(name_opt) {
                                    out.insert(first.to_owned());
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}

fn format_page_ranges(nums: &[u32]) -> String {
    if nums.is_empty() {
        return String::new();
    }
    let mut parts = Vec::new();
    let mut start = nums[0];
    let mut prev = nums[0];
    for &n in &nums[1..] {
        if n == prev + 1 {
            prev = n;
        } else {
            if start == prev {
                parts.push(start.to_string());
            } else {
                parts.push(format!("{start}-{prev}"));
            }
            start = n;
            prev = n;
        }
    }
    if start == prev {
        parts.push(start.to_string());
    } else {
        parts.push(format!("{start}-{prev}"));
    }
    parts.join(", ")
}

fn inspect_colors(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (doc, _, _) = load_doc(input, opts)?;
    let mut spaces = BTreeSet::new();
    let mut operators = BTreeSet::new();
    let pages = doc.get_pages();
    let mut page_details = Vec::new();
    let mut color_pages = Vec::new();
    let mut grayscale_pages = Vec::new();
    let mut visited_forms = HashSet::new();

    for (&pno, &id) in &pages {
        let mut p_spaces = BTreeSet::new();
        let res = merged_page_resources(&doc, id);
        collect_color_spaces_from_dict(&doc, &res, &mut p_spaces, &mut visited_forms);

        let mut p_is_color = false;
        if let Ok(content) = doc.get_and_decode_page_content(id) {
            for op in &content.operations {
                match op.operator.as_str() {
                    "rg" | "RG" => {
                        operators.insert(op.operator.clone());
                        p_spaces.insert("DeviceRGB".to_owned());
                        let vals: Vec<f32> = op.operands.iter().filter_map(op_float).collect();
                        if vals.len() == 3
                            && ((vals[0] - vals[1]).abs() > 0.02
                                || (vals[1] - vals[2]).abs() > 0.02)
                        {
                            p_is_color = true;
                        }
                    }
                    "k" | "K" => {
                        operators.insert(op.operator.clone());
                        p_spaces.insert("DeviceCMYK".to_owned());
                        let vals: Vec<f32> = op.operands.iter().filter_map(op_float).collect();
                        if vals.len() == 4 && (vals[0] > 0.02 || vals[1] > 0.02 || vals[2] > 0.02) {
                            p_is_color = true;
                        }
                    }
                    "g" | "G" => {
                        operators.insert(op.operator.clone());
                        p_spaces.insert("DeviceGray".to_owned());
                    }
                    "cs" | "CS" => {
                        operators.insert(op.operator.clone());
                        if let Some(name) = op.operands.first().and_then(name_opt) {
                            p_spaces.insert(name.to_owned());
                        }
                    }
                    "sc" | "SC" | "scn" | "SCN" => {
                        operators.insert(op.operator.clone());
                        let vals: Vec<f32> = op.operands.iter().filter_map(op_float).collect();
                        if vals.len() >= 3
                            && ((vals[0] - vals[1]).abs() > 0.02
                                || (vals[1] - vals[2]).abs() > 0.02)
                        {
                            p_is_color = true;
                        }
                    }
                    _ => {}
                }
            }
        }
        if p_spaces.iter().any(|s| {
            s.contains("RGB")
                || s.contains("CMYK")
                || s == "Separation"
                || s == "DeviceN"
                || s == "ICCBased"
        }) {
            p_is_color = true;
        }
        if p_is_color {
            color_pages.push(pno);
        } else {
            grayscale_pages.push(pno);
        }
        for s in &p_spaces {
            spaces.insert(s.clone());
        }
        page_details.push(json!({
            "page": pno,
            "is_color": p_is_color,
            "color_mode": if p_is_color { "color" } else { "grayscale" },
            "color_spaces": p_spaces.into_iter().collect::<Vec<_>>(),
        }));
    }

    let space_list: Vec<String> = spaces.into_iter().collect();
    let has_rgb = space_list.iter().any(|s| s.contains("RGB"));
    let has_cmyk = space_list.iter().any(|s| s.contains("CMYK"));
    let has_gray = space_list.iter().any(|s| s.contains("Gray"));
    let has_spot = space_list
        .iter()
        .any(|s| s == "Separation" || s == "DeviceN" || s == "ICCBased");

    Ok(ToolOutput::json(json!({
        "color_spaces": space_list,
        "operators": operators.into_iter().collect::<Vec<_>>(),
        "has_rgb": has_rgb,
        "has_cmyk": has_cmyk,
        "has_gray": has_gray,
        "has_spot": has_spot,
        "pages": pages.len(),
        "color_pages": color_pages,
        "grayscale_pages": grayscale_pages,
        "color_pages_range": format_page_ranges(&color_pages),
        "page_details": page_details,
    })))
}

// =========================================================================
// pdf-attachments: List, Extract, Add, Remove Embedded Files
// =========================================================================

struct FoundAttachment {
    obj_id: ObjectId,
    name: String,
    mime: String,
    desc: String,
    stream_id: Option<ObjectId>,
    bytes: Vec<u8>,
}

fn collect_attachments(doc: &Document) -> Vec<FoundAttachment> {
    let mut found = Vec::new();
    let mut seen_ids = HashSet::new();

    let mut inspect_filespec = |id: ObjectId, d: &lopdf::Dictionary| {
        if !seen_ids.insert(id) {
            return;
        }
        let name = d
            .get(b"UF")
            .ok()
            .or_else(|| d.get(b"F").ok())
            .and_then(|o| o.as_str().ok())
            .map(decode_pdf_text_string)
            .unwrap_or_else(|| format!("attachment-{}.bin", id.0));
        let desc = d
            .get(b"Desc")
            .ok()
            .and_then(|o| o.as_str().ok())
            .map(decode_pdf_text_string)
            .unwrap_or_default();

        let mut stream_id = None;
        let mut raw_bytes = Vec::new();
        let mut mime = "application/octet-stream".to_owned();

        if let Some(ef) = d.get(b"EF").ok().and_then(|o| deref_dict(doc, o)) {
            if let Ok(eid) = ef
                .get(b"UF")
                .or_else(|_| ef.get(b"F"))
                .and_then(Object::as_reference)
            {
                stream_id = Some(eid);
                if let Ok(Object::Stream(s)) = doc.get_object(eid) {
                    if let Some(sub) = s.dict.get(b"Subtype").ok().and_then(name_opt) {
                        // PDF encodes '/' in subtype as '#2F'
                        mime = sub.replace("#2F", "/").replace("#2f", "/");
                    }
                    raw_bytes = s
                        .decompressed_content()
                        .unwrap_or_else(|_| s.content.clone());
                }
            }
        }
        found.push(FoundAttachment {
            obj_id: id,
            name,
            mime,
            desc,
            stream_id,
            bytes: raw_bytes,
        });
    };

    for (&id, obj) in &doc.objects {
        if let Object::Dictionary(d) = obj {
            if d.get(b"Type").ok().and_then(name_opt) == Some("Filespec") || d.has(b"EF") {
                inspect_filespec(id, d);
            }
        }
    }
    found
}

fn manage_attachments(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (mut doc, _, _) = load_doc(input, opts)?;
    let action = str_field(input, &["action", "mode"]).unwrap_or_else(|| {
        if input.get("add").is_some() || input.get("attach").is_some() {
            "add"
        } else if input.get("remove").is_some() || bool_or(input, "remove_all", false) {
            "remove"
        } else if bool_or(input, "extract", false) {
            "extract"
        } else {
            "list"
        }
    });

    match action {
        "extract" => {
            let items = collect_attachments(&doc);
            let meta: Vec<Value> = items
                .iter()
                .map(|a| {
                    json!({
                        "name": a.name,
                        "mime": a.mime,
                        "size": a.bytes.len(),
                        "description": a.desc,
                        "object": format!("{} {}", a.obj_id.0, a.obj_id.1),
                    })
                })
                .collect();
            let artifacts: Vec<Artifact> = items
                .into_iter()
                .map(|a| Artifact::new(a.name, a.mime, a.bytes))
                .collect();
            let as_zip = bool_or(input, "as_zip", false);
            let out_arts = if as_zip && !artifacts.is_empty() {
                let mut buf = Cursor::new(Vec::new());
                {
                    let mut zw = zip::ZipWriter::new(&mut buf);
                    let zo = zip::write::SimpleFileOptions::default();
                    for a in &artifacts {
                        let _ = zw.start_file(&a.filename, zo);
                        let _ = zw.write_all(&a.bytes);
                    }
                    let _ = zw.finish();
                }
                vec![Artifact::new(
                    "attachments.zip",
                    "application/zip",
                    buf.into_inner(),
                )]
            } else {
                artifacts
            };
            Ok(ToolOutput {
                result: json!({"attachments": meta, "count": meta.len()}),
                artifacts: out_arts,
                warnings: vec![],
            })
        }
        "add" => {
            let to_add = input
                .get("add")
                .or_else(|| input.get("attach"))
                .or_else(|| input.get("files"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if to_add.is_empty() {
                return Err(ToolError::field(
                    "files",
                    "at least one file is required to attach",
                ));
            }
            let mut added_names = Vec::new();
            let mut new_pairs: Vec<(String, ObjectId)> = Vec::new();

            for (i, item) in to_add.iter().enumerate() {
                let raw = bytes(item, opts)?;
                let name = str_field(item, &["name", "filename"])
                    .map(omni_utility_core::sanitize_filename)
                    .unwrap_or_else(|| format!("attachment-{}.bin", i + 1));
                let mime = str_field(item, &["mime"])
                    .unwrap_or("application/octet-stream")
                    .replace('/', "#2F");
                let mut ef_stream = Stream::new(
                    dictionary! {
                        "Type" => "EmbeddedFile",
                        "Subtype" => mime,
                        "Params" => dictionary! { "Size" => raw.len() as i64 },
                    },
                    raw,
                );
                let _ = ef_stream.compress();
                let ef_id = doc.add_object(ef_stream);
                let fs_id = doc.add_object(dictionary! {
                    "Type" => "Filespec",
                    "F" => encode_pdf_text_string(&name),
                    "UF" => encode_pdf_text_string(&name),
                    "EF" => dictionary! { "F" => ef_id, "UF" => ef_id },
                });
                added_names.push(name.clone());
                new_pairs.push((name, fs_id));
            }

            // Merge into Catalog /Names /EmbeddedFiles /Names array.
            let cat_id = doc
                .trailer
                .get(b"Root")
                .and_then(Object::as_reference)
                .map_err(|_| ToolError::new(ErrorCode::Internal, "PDF is missing catalog"))?;
            let mut names_arr: Vec<Object> = Vec::new();
            if let Ok(cat) = doc.get_dictionary(cat_id) {
                if let Some(names_d) = cat.get(b"Names").ok().and_then(|o| deref_dict(&doc, o)) {
                    if let Some(ef_d) = names_d
                        .get(b"EmbeddedFiles")
                        .ok()
                        .and_then(|o| deref_dict(&doc, o))
                    {
                        if let Ok(arr) = ef_d.get(b"Names").and_then(Object::as_array) {
                            names_arr = arr.clone();
                        }
                    }
                }
            }
            for (name, fs_id) in new_pairs {
                names_arr.push(encode_pdf_text_string(&name));
                names_arr.push(Object::Reference(fs_id));
            }
            let ef_tree_id = doc.add_object(dictionary! { "Names" => names_arr });
            let names_dict_id = doc.add_object(dictionary! { "EmbeddedFiles" => ef_tree_id });
            if let Ok(cat) = doc.get_dictionary_mut(cat_id) {
                cat.set("Names", Object::Reference(names_dict_id));
            }

            let out_bytes = save(&mut doc)?;
            Ok(ToolOutput {
                result: json!({"added": added_names, "count": added_names.len()}),
                artifacts: vec![Artifact::new("attached.pdf", "application/pdf", out_bytes)],
                warnings: vec![],
            })
        }
        "remove" => {
            let remove_all = bool_or(input, "remove_all", false);
            let targets: HashSet<String> = input
                .get("remove")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(ToOwned::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let items = collect_attachments(&doc);
            let mut removed = Vec::new();
            let mut rm_ids = HashSet::new();
            for item in items {
                if remove_all || targets.contains(&item.name) {
                    removed.push(item.name);
                    rm_ids.insert(item.obj_id);
                    if let Some(sid) = item.stream_id {
                        doc.objects.remove(&sid);
                    }
                    doc.objects.remove(&item.obj_id);
                }
            }
            if let Ok(cat) = doc.catalog_mut() {
                if remove_all {
                    if let Ok(names_id) = cat.get(b"Names").and_then(Object::as_reference) {
                        if let Ok(nd) = doc.get_dictionary_mut(names_id) {
                            nd.remove(b"EmbeddedFiles");
                        }
                    }
                }
            }
            let out_bytes = save(&mut doc)?;
            Ok(ToolOutput {
                result: json!({"removed": removed, "count": removed.len()}),
                artifacts: vec![Artifact::new(
                    "cleaned-attachments.pdf",
                    "application/pdf",
                    out_bytes,
                )],
                warnings: vec![],
            })
        }
        _ => {
            let items = collect_attachments(&doc);
            let list: Vec<Value> = items
                .into_iter()
                .map(|a| {
                    json!({
                        "name": a.name,
                        "mime": a.mime,
                        "size": a.bytes.len(),
                        "description": a.desc,
                        "object": format!("{} {}", a.obj_id.0, a.obj_id.1),
                    })
                })
                .collect();
            Ok(ToolOutput::json(
                json!({"attachments": list, "count": list.len()}),
            ))
        }
    }
}

// =========================================================================
// compare-pdf: Per-page text diff (similar) + metadata/dim diff + visual diff
// =========================================================================

fn compare_pdfs(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let a_bytes = bytes_field(input, "left", Some("left_path"), opts)?;
    let b_bytes = bytes_field(input, "right", Some("right_path"), opts)?;

    let mut doc_a = Document::load_mem(&a_bytes)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("left PDF: {e}")))?;
    let mut doc_b = Document::load_mem(&b_bytes)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("right PDF: {e}")))?;

    if doc_a.trailer.get(b"Encrypt").is_ok() {
        let pw = str_field(input, &["left_password", "password"]).unwrap_or("");
        super::crypto::decrypt_document(&mut doc_a, pw)?;
    }
    if doc_b.trailer.get(b"Encrypt").is_ok() {
        let pw = str_field(input, &["right_password", "password"]).unwrap_or("");
        super::crypto::decrypt_document(&mut doc_b, pw)?;
    }

    let clean_a = if doc_a.trailer.get(b"Encrypt").is_ok() || input.get("left_password").is_some() {
        save(&mut doc_a)?
    } else {
        a_bytes
    };
    let clean_b = if doc_b.trailer.get(b"Encrypt").is_ok() || input.get("right_password").is_some()
    {
        save(&mut doc_b)?
    } else {
        b_bytes
    };

    let pages_a_text = extract_text_per_page(&clean_a).unwrap_or_default();
    let pages_b_text = extract_text_per_page(&clean_b).unwrap_or_default();
    let ta = pages_a_text.join("\n");
    let tb = pages_b_text.join("\n");

    let diff = similar::TextDiff::from_lines(&ta, &tb);
    let mut changed_lines = 0usize;
    let mut hunks = Vec::new();
    for change in diff.iter_all_changes() {
        match change.tag() {
            similar::ChangeTag::Insert => {
                changed_lines += 1;
                if hunks.len() < 200 {
                    hunks.push(json!({"op": "+", "text": change.value()}));
                }
            }
            similar::ChangeTag::Delete => {
                changed_lines += 1;
                if hunks.len() < 200 {
                    hunks.push(json!({"op": "-", "text": change.value()}));
                }
            }
            similar::ChangeTag::Equal => {}
        }
    }

    let pages_a = doc_a.get_pages();
    let pages_b = doc_b.get_pages();
    let max_pages = pages_a.len().max(pages_b.len());
    let mut page_diffs = Vec::new();
    for i in 0..max_pages {
        let pno = (i + 1) as u32;
        let dim_a = pages_a
            .get(&pno)
            .map(|id| effective_box(&doc_a, *id, 595.0, 842.0));
        let dim_b = pages_b
            .get(&pno)
            .map(|id| effective_box(&doc_b, *id, 595.0, 842.0));
        let txt_a = pages_a_text.get(i).map(String::as_str).unwrap_or("");
        let txt_b = pages_b_text.get(i).map(String::as_str).unwrap_or("");
        page_diffs.push(json!({
            "page": pno,
            "text_equal": txt_a == txt_b,
            "dimensions_equal": dim_a == dim_b,
            "chars_left": txt_a.chars().count(),
            "chars_right": txt_b.chars().count(),
        }));
    }

    let meta_a = read_pdf_metadata(&doc_a);
    let meta_b = read_pdf_metadata(&doc_b);

    let want_visual = bool_or(input, "visual", false)
        || matches!(str_field(input, &["mode"]), Some("visual" | "both"));
    let mut visual_diff = Vec::new();
    let mut diff_artifacts = Vec::new();
    if want_visual && pdfium().is_ok() {
        let dpi = u64_or(input, "dpi", 96).clamp(36, 200) as u16;
        let nums: Vec<u32> = (1..=(pages_a.len().min(pages_b.len()).min(20)) as u32).collect();
        if let (Ok(arts_a), Ok(arts_b)) = (
            render_pages(&clean_a, &nums, dpi, "png", 90, None, false),
            render_pages(&clean_b, &nums, dpi, "png", 90, None, false),
        ) {
            for (idx, (aa, ab)) in arts_a.iter().zip(arts_b.iter()).enumerate() {
                if let (Ok(ia), Ok(ib)) = (
                    ::image::load_from_memory(&aa.bytes),
                    ::image::load_from_memory(&ab.bytes),
                ) {
                    let ra = ia.to_rgba8();
                    let rb = if ib.width() != ra.width() || ib.height() != ra.height() {
                        ::image::imageops::resize(
                            &ib.to_rgba8(),
                            ra.width(),
                            ra.height(),
                            ::image::imageops::FilterType::Triangle,
                        )
                    } else {
                        ib.to_rgba8()
                    };
                    let mut diff_img = ::image::RgbaImage::new(ra.width(), ra.height());
                    let mut changed_px = 0usize;
                    let total_px = (ra.width() as usize * ra.height() as usize).max(1);
                    for (x, y, pa) in ra.enumerate_pixels() {
                        let pb = rb.get_pixel(x, y);
                        let d = pa.0[0]
                            .abs_diff(pb.0[0])
                            .max(pa.0[1].abs_diff(pb.0[1]))
                            .max(pa.0[2].abs_diff(pb.0[2]));
                        if d > 12 {
                            changed_px += 1;
                            diff_img.put_pixel(x, y, ::image::Rgba([220, 38, 38, 255]));
                        } else {
                            diff_img.put_pixel(
                                x,
                                y,
                                ::image::Rgba([
                                    (u16::from(pa.0[0]) + 255) as u8 / 2,
                                    (u16::from(pa.0[1]) + 255) as u8 / 2,
                                    (u16::from(pa.0[2]) + 255) as u8 / 2,
                                    255,
                                ]),
                            );
                        }
                    }
                    let pct = ((changed_px as f64 / total_px as f64) * 10000.0).round() / 100.0;
                    visual_diff.push(json!({
                        "page": idx + 1,
                        "changed_pixels": changed_px,
                        "diff_percent": pct,
                    }));
                    let mut png_buf = Vec::new();
                    if ::image::DynamicImage::ImageRgba8(diff_img)
                        .write_to(&mut Cursor::new(&mut png_buf), ::image::ImageFormat::Png)
                        .is_ok()
                    {
                        diff_artifacts.push(Artifact::new(
                            format!("diff-page-{}.png", idx + 1),
                            "image/png",
                            png_buf,
                        ));
                    }
                }
            }
        }
    }

    Ok(ToolOutput {
        result: json!({
            "equal": ta == tb && pages_a.len() == pages_b.len(),
            "chars_left": ta.len(),
            "chars_right": tb.len(),
            "pages_left": pages_a.len(),
            "pages_right": pages_b.len(),
            "changed_lines": changed_lines,
            "hunks": hunks,
            "page_diffs": page_diffs,
            "metadata_equal": meta_a == meta_b,
            "metadata_left": meta_a,
            "metadata_right": meta_b,
            "visual_diff": visual_diff,
        }),
        artifacts: diff_artifacts,
        warnings: vec![],
    })
}

// =========================================================================
// pdf-toolkit, pdf-presenter, pdf-reader (Un-collapsed Studio / Present / View)
// =========================================================================

fn collect_page_sizes(doc: &Document) -> Vec<Value> {
    doc.get_pages()
        .iter()
        .map(|(n, id)| {
            let [x0, y0, x1, y1] = page_mediabox(doc, *id, 595.0, 842.0);
            let w = x1 - x0;
            let h = y1 - y0;
            json!({
                "page": n,
                "width": w,
                "height": h,
                "paper_size": classify_paper_size(w, h),
                "orientation": if w > h { "landscape" } else { "portrait" },
            })
        })
        .collect()
}

fn studio_pdf(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let has_actions = input
        .get("actions")
        .or_else(|| input.get("operations"))
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty());
    let has_files = input
        .get("files")
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty());

    if !has_actions && !has_files {
        let (doc, data, was_enc) = load_doc(input, opts)?;
        let pages_map = doc.get_pages();
        let page_sizes = collect_page_sizes(&doc);
        let metadata = read_pdf_metadata(&doc);
        let title = metadata.get("Title").cloned();
        let outlines = extract_outline_tree(&doc);
        return Ok(ToolOutput::json(json!({
            "pages": pages_map.len(),
            "page_sizes": page_sizes,
            "version": doc.version,
            "bytes": data.len(),
            "title": title,
            "metadata": metadata,
            "has_outlines": !outlines.is_empty(),
            "was_encrypted": was_enc,
            "available_tools": [
                "merge-pdf",
                "split-pdf",
                "compress-pdf",
                "rotate-pdf-pages",
                "pdf-to-text",
                "protect-pdf",
                "redact-pdf"
            ]
        })));
    }

    let (mut doc, root_pages, _) = if input.get("file_base64").is_some()
        || input.get("data_uri").is_some()
        || input.get("path").is_some()
        || input.get("file").is_some()
    {
        let (d, _, _) = load_doc(input, opts)?;
        let pr = d
            .catalog()
            .and_then(|c| c.get(b"Pages"))
            .and_then(Object::as_reference)
            .map_err(|_| ToolError::new(ErrorCode::Internal, "PDF is missing Pages"))?;
        (d, pr, ObjectId::default())
    } else {
        new_pdf()?
    };

    let mut ops_done = 0usize;
    if let Some(files) = input.get("files").and_then(Value::as_array) {
        let mut imported_ids = Vec::new();
        for item in files {
            let b = bytes(item, opts)?;
            if b.starts_with(b"%PDF") {
                let (src, _, _) = load_doc(item, opts)?;
                let mut map = HashMap::new();
                for pid in src.get_pages().values() {
                    imported_ids.push(import_page(&mut doc, &src, *pid, &mut map)?);
                }
            } else if let Ok(img) = ::image::load_from_memory(&b) {
                let img_pdf = super::create::images_to_pdf_raw(vec![img], 88)?;
                if let Ok(src) = Document::load_mem(&img_pdf) {
                    let mut map = HashMap::new();
                    for pid in src.get_pages().values() {
                        imported_ids.push(import_page(&mut doc, &src, *pid, &mut map)?);
                    }
                }
            }
        }
        append_imported(&mut doc, root_pages, &imported_ids);
        ops_done += 1;
    }

    if let Some(actions) = input
        .get("actions")
        .or_else(|| input.get("operations"))
        .and_then(Value::as_array)
    {
        for act in actions {
            let kind = str_field(act, &["op", "action", "type"]).unwrap_or("");
            match kind {
                "reorder" => {
                    let order = page_numbers(act)?;
                    set_page_order_safe(&mut doc, &order)?;
                    ops_done += 1;
                }
                "rotate" => {
                    let map = doc.get_pages();
                    let pages = page_numbers(act)?;
                    let deg = super::pages::parse_signed_i64(act, "degrees", 90);
                    for n in pages {
                        if let Some(&id) = map.get(&n) {
                            let cur = effective_rotate(&doc, id);
                            let next = (cur + deg).rem_euclid(360);
                            if let Ok(d) = doc.get_dictionary_mut(id) {
                                d.set("Rotate", Object::Integer(next));
                            }
                        }
                    }
                    ops_done += 1;
                }
                "delete" => {
                    let pages = page_numbers(act)?;
                    doc.delete_pages(&pages);
                    ops_done += 1;
                }
                "duplicate" => {
                    let map = doc.get_pages();
                    let pno = u64_or(act, "page", 1) as u32;
                    if let Some(&pid) = map.get(&pno) {
                        let snap = doc.clone();
                        let mut sm = HashMap::new();
                        let dup = clone_page_fresh(&mut doc, &snap, pid, &mut sm)?;
                        append_imported(&mut doc, root_pages, &[dup]);
                    }
                    ops_done += 1;
                }
                "insert_blank" => {
                    let after = u64_or(act, "after", doc.get_pages().len() as u64) as usize;
                    let w = f64_or(act, "width", 595.28) as f32;
                    let h = f64_or(act, "height", 841.89) as f32;
                    insert_blank_page(&mut doc, after, w, h)?;
                    ops_done += 1;
                }
                _ => {}
            }
        }
    }

    let page_sizes = collect_page_sizes(&doc);
    let pages_count = doc.get_pages().len();
    let out_bytes = save(&mut doc)?;
    Ok(ToolOutput {
        result: json!({
            "pages": pages_count,
            "page_sizes": page_sizes,
            "operations_applied": ops_done,
        }),
        artifacts: vec![Artifact::new("studio.pdf", "application/pdf", out_bytes)],
        warnings: vec![],
    })
}

fn present_pdf(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (mut doc, data, was_enc) = load_doc(input, opts)?;
    let clean = if was_enc { save(&mut doc)? } else { data };
    let pages_map = doc.get_pages();
    let page_sizes = collect_page_sizes(&doc);
    let metadata = read_pdf_metadata(&doc);
    let title = metadata.get("Title").cloned();
    let slide_texts = extract_text_per_page(&clean).unwrap_or_default();

    let slides: Vec<Value> = page_sizes
        .iter()
        .enumerate()
        .map(|(i, sz)| {
            let mut obj = sz.clone();
            if let Some(m) = obj.as_object_mut() {
                let w = m.get("width").and_then(Value::as_f64).unwrap_or(595.0);
                let h = m.get("height").and_then(Value::as_f64).unwrap_or(842.0);
                m.insert(
                    "aspect_ratio".to_owned(),
                    json!(((w / h.max(1.0)) * 100.0).round() / 100.0),
                );
                if let Some(t) = slide_texts.get(i) {
                    let preview: String = t.chars().take(240).collect();
                    m.insert("notes".to_owned(), json!(preview));
                }
            }
            obj
        })
        .collect();

    let want_render = bool_or(input, "render", false) || input.get("slide").is_some();
    let mut artifacts = Vec::new();
    if want_render {
        let target_slides: Vec<u32> = if let Some(s) = input.get("slide").and_then(Value::as_u64) {
            vec![s as u32]
        } else {
            pages_map.keys().copied().take(50).collect()
        };
        let dpi = u64_or(input, "dpi", 120).clamp(36, 300) as u16;
        let fmt = str_field(input, &["format"]).unwrap_or("png");
        if let Ok(arts) = render_pages(&clean, &target_slides, dpi, fmt, 85, None, false) {
            artifacts = arts;
        }
    }

    Ok(ToolOutput {
        result: json!({
            "pages": pages_map.len(),
            "slides": slides,
            "version": doc.version,
            "bytes": clean.len(),
            "title": title,
            "rendered_slides": artifacts.len(),
        }),
        artifacts,
        warnings: vec![],
    })
}

fn view_pdf(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (mut doc, data, was_enc) = load_doc(input, opts)?;
    let clean = if was_enc { save(&mut doc)? } else { data };
    let pages_map = doc.get_pages();
    let page_sizes = collect_page_sizes(&doc);
    let metadata = read_pdf_metadata(&doc);
    let outlines = extract_outline_tree(&doc);

    let per_page_text = extract_text_per_page(&clean).unwrap_or_default();
    let full_text = per_page_text.join("\n");
    let is_scanned = full_text.trim().is_empty();

    let search_hits = str_field(input, &["search", "query"]).map(|q| {
        let ql = q.to_lowercase();
        let mut hits = Vec::new();
        for (idx, pt) in per_page_text.iter().enumerate() {
            let lower = pt.to_lowercase();
            let count = lower.matches(&ql).count();
            if count > 0 {
                hits.push(json!({
                    "page": idx + 1,
                    "matches": count,
                }));
            }
        }
        hits
    });

    let mut artifacts = Vec::new();
    let mut warnings = Vec::new();
    if is_scanned {
        warnings
            .push("PDF does not contain a text layer (it may be a scanned document).".to_owned());
    }
    if bool_or(input, "render", false) {
        let nums: Vec<u32> = if input.get("pages").is_some() || input.get("range").is_some() {
            page_numbers(input)?
        } else {
            pages_map.keys().copied().take(20).collect()
        };
        let dpi = u64_or(input, "dpi", 120).clamp(36, 300) as u16;
        if let Ok(arts) = render_pages(&clean, &nums, dpi, "png", 85, None, false) {
            artifacts = arts;
        }
    }

    Ok(ToolOutput {
        result: json!({
            "pages": pages_map.len(),
            "page_sizes": page_sizes,
            "version": doc.version,
            "bytes": clean.len(),
            "metadata": metadata,
            "outlines": outlines,
            "text": full_text,
            "per_page": per_page_text.iter().enumerate().map(|(i, t)| json!({"page": i + 1, "text": t})).collect::<Vec<_>>(),
            "is_scanned": is_scanned,
            "search_hits": search_hits,
        }),
        artifacts,
        warnings,
    })
}
