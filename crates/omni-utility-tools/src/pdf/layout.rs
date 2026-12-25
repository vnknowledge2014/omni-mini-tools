//! PDF layout & imposition tools using Vector Form XObjects (`BBox` + `cm`):
//! `crop-pdf-margins`, `resize-pdf-pages`, `add-pdf-margins`, `pdf-nup-layout`, `pdf-booklet-imposition`.

use crate::common::*;
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use omni_utility_core::{Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

use super::{
    effective_box, load_doc, new_pdf, page_numbers,
    pages::{append_imported, form_xobject_cm, import_page, page_to_form_xobject},
    paper_size_pts, save, unit_scale,
};

fn build_imposition_page(
    dest: &mut Document,
    pages_root: ObjectId,
    sheet_w: f32,
    sheet_h: f32,
    placements: Vec<(ObjectId, [f32; 6])>,
    extra_ops: &str,
) -> ObjectId {
    let mut xobj_dict = lopdf::Dictionary::new();
    let mut stream_str = String::new();
    for (idx, (fid, m)) in placements.into_iter().enumerate() {
        let name = format!("Fm{idx}");
        xobj_dict.set(name.as_bytes(), Object::Reference(fid));
        stream_str.push_str(&format!(
            "q {:.6} {:.6} {:.6} {:.6} {:.4} {:.4} cm /{name} Do Q\n",
            m[0], m[1], m[2], m[3], m[4], m[5]
        ));
    }
    if !extra_ops.is_empty() {
        stream_str.push_str(extra_ops);
    }
    let mut cs = Stream::new(dictionary! {}, stream_str.into_bytes());
    let _ = cs.compress();
    let cid = dest.add_object(cs);
    dest.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_root,
        "MediaBox" => vec![
            Object::Real(0.0),
            Object::Real(0.0),
            Object::Real(sheet_w),
            Object::Real(sheet_h),
        ],
        "CropBox" => vec![
            Object::Real(0.0),
            Object::Real(0.0),
            Object::Real(sheet_w),
            Object::Real(sheet_h),
        ],
        "Resources" => dictionary! { "XObject" => Object::Dictionary(xobj_dict) },
        "Contents" => cid,
    })
}

fn auto_detect_crop_box(pdf_bytes: &[u8], page_num: u32, orig_box: [f32; 4]) -> Option<[f32; 4]> {
    use pdfium_render::prelude::*;
    let pdfium = super::render::pdfium().ok()?;
    let doc = pdfium.load_pdf_from_byte_slice(pdf_bytes, None).ok()?;
    let page = doc.pages().get((page_num.saturating_sub(1)) as u16).ok()?;
    let cfg = PdfRenderConfig::new()
        .set_target_width(300)
        .set_maximum_height(450);
    let img = page.render_with_config(&cfg).ok()?.as_image().to_rgb8();
    let (iw, ih) = (img.width(), img.height());
    if iw == 0 || ih == 0 {
        return None;
    }
    let mut min_x = iw;
    let mut min_y = ih;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for y in 0..ih {
        for x in 0..iw {
            let p = img.get_pixel(x, y);
            if p.0[0] < 245 || p.0[1] < 245 || p.0[2] < 245 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x || min_y > max_y {
        return None;
    }
    let bw = orig_box[2] - orig_box[0];
    let bh = orig_box[3] - orig_box[1];
    let pad = 6.0f32;
    let llx = (orig_box[0] + (min_x as f32 / iw as f32) * bw - pad).max(orig_box[0]);
    let urx = (orig_box[0] + ((max_x + 1) as f32 / iw as f32) * bw + pad).min(orig_box[2]);
    // Image y=0 is top, PDF y=0 is bottom.
    let lly = (orig_box[3] - ((max_y + 1) as f32 / ih as f32) * bh - pad).max(orig_box[1]);
    let ury = (orig_box[3] - (min_y as f32 / ih as f32) * bh + pad).min(orig_box[3]);
    if urx > llx + 4.0 && ury > lly + 4.0 {
        Some([llx, lly, urx, ury])
    } else {
        None
    }
}

pub(crate) fn run_layout(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "crop-pdf-margins" => {
            let (mut doc, data, was_enc) = load_doc(input, opts)?;
            let scale = unit_scale(str_field(input, &["unit"]).unwrap_or("pt"));
            let has_sides = input.get("top").is_some()
                || input.get("right").is_some()
                || input.get("bottom").is_some()
                || input.get("left").is_some();
            let uniform = f64_or(input, "margin", 0.0).clamp(0.0, 5000.0) as f32 * scale;
            let top =
                f64_or(input, "top", f64::from(uniform / scale)).clamp(0.0, 5000.0) as f32 * scale;
            let right = f64_or(input, "right", f64::from(uniform / scale)).clamp(0.0, 5000.0)
                as f32
                * scale;
            let bottom = f64_or(input, "bottom", f64::from(uniform / scale)).clamp(0.0, 5000.0)
                as f32
                * scale;
            let left =
                f64_or(input, "left", f64::from(uniform / scale)).clamp(0.0, 5000.0) as f32 * scale;
            let auto_crop = bool_or(input, "auto_crop", false);
            let trim_mediabox = bool_or(input, "trim_mediabox", true);

            let explicit_box = input.get("box").and_then(Value::as_array).and_then(|arr| {
                let v: Vec<f32> = arr
                    .iter()
                    .filter_map(|x| x.as_f64().map(|f| f as f32 * scale))
                    .collect();
                if v.len() == 4 {
                    Some([v[0], v[1], v[0] + v[2].max(1.0), v[1] + v[3].max(1.0)])
                } else {
                    None
                }
            });
            let clean_bytes = if auto_crop && was_enc {
                save(&mut doc)?
            } else {
                data
            };

            let all_pages = doc.get_pages();
            let target_nums: HashSet<u32> =
                if input.get("pages").is_some() || input.get("range").is_some() {
                    page_numbers(input)?.into_iter().collect()
                } else {
                    all_pages.keys().copied().collect()
                };

            let mut cropped = 0usize;
            for (n, id) in all_pages {
                if !target_nums.contains(&n) {
                    continue;
                }
                let orig = effective_box(&doc, id, 595.0, 842.0);
                let new_box = if let Some(b) = explicit_box {
                    [
                        b[0].max(orig[0]),
                        b[1].max(orig[1]),
                        b[2].min(orig[2]).max(b[0] + 1.0),
                        b[3].min(orig[3]).max(b[1] + 1.0),
                    ]
                } else if auto_crop && !has_sides && uniform == 0.0 {
                    auto_detect_crop_box(&clean_bytes, n, orig).unwrap_or(orig)
                } else {
                    let x0 = orig[0] + left;
                    let y0 = orig[1] + bottom;
                    let x1 = (orig[2] - right).max(x0 + 1.0);
                    let y1 = (orig[3] - top).max(y0 + 1.0);
                    [x0, y0, x1, y1]
                };
                if let Ok(d) = doc.get_dictionary_mut(id) {
                    let arr: Vec<Object> = new_box.iter().map(|v| Object::Real(*v)).collect();
                    d.set("CropBox", Object::Array(arr.clone()));
                    if trim_mediabox {
                        d.set("MediaBox", Object::Array(arr));
                    }
                    cropped += 1;
                }
            }
            let bytes = save(&mut doc)?;
            Ok(ToolOutput {
                result: json!({
                    "pages": cropped,
                    "auto_crop": auto_crop,
                    "trim_mediabox": trim_mediabox
                }),
                artifacts: vec![Artifact::new("cropped.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "resize-pdf-pages" => {
            let (src, _, _) = load_doc(input, opts)?;
            let scale = unit_scale(str_field(input, &["unit"]).unwrap_or("pt"));
            let paper = str_field(input, &["paper_size", "size", "paper"]);
            let orientation = str_field(input, &["orientation"]).unwrap_or("auto");
            let fit = str_field(input, &["fit"]).unwrap_or("contain");

            let custom_w = input
                .get("width")
                .and_then(Value::as_f64)
                .map(|v| (v as f32 * scale).clamp(36.0, 14400.0));
            let custom_h = input
                .get("height")
                .and_then(Value::as_f64)
                .map(|v| (v as f32 * scale).clamp(36.0, 14400.0));
            let (base_w, base_h) = if let Some(p) = paper {
                paper_size_pts(p).unwrap_or((595.28, 841.89))
            } else if let (Some(w), Some(h)) = (custom_w, custom_h) {
                (w, h)
            } else {
                (custom_w.unwrap_or(595.28), custom_h.unwrap_or(841.89))
            };

            let src_pages = src.get_pages();
            let target_nums: HashSet<u32> =
                if input.get("pages").is_some() || input.get("range").is_some() {
                    page_numbers(input)?.into_iter().collect()
                } else {
                    src_pages.keys().copied().collect()
                };

            let (mut dest, pages_root, _) = new_pdf()?;
            let mut resource_map = HashMap::new();
            let mut import_map = HashMap::new();
            let mut new_pages = Vec::new();

            for (n, pid) in &src_pages {
                if !target_nums.contains(n) {
                    new_pages.push(import_page(&mut dest, &src, *pid, &mut import_map)?);
                    continue;
                }
                let (fid, src_bbox, src_rot) =
                    page_to_form_xobject(&mut dest, &src, *pid, &mut resource_map)?;
                let rw = (src_bbox[2] - src_bbox[0]).abs();
                let rh = (src_bbox[3] - src_bbox[1]).abs();
                let (eff_w, eff_h) = if src_rot == 90 || src_rot == 270 {
                    (rh, rw)
                } else {
                    (rw, rh)
                };
                let (tw, th) = match orientation {
                    "landscape" => (base_w.max(base_h), base_w.min(base_h)),
                    "portrait" => (base_w.min(base_h), base_w.max(base_h)),
                    "auto" if paper.is_some() && eff_w > eff_h => {
                        (base_w.max(base_h), base_w.min(base_h))
                    }
                    _ => (base_w, base_h),
                };
                let cm = form_xobject_cm(src_bbox, src_rot, 0.0, 0.0, tw, th, fit);
                let out_pid =
                    build_imposition_page(&mut dest, pages_root, tw, th, vec![(fid, cm)], "");
                new_pages.push(out_pid);
            }
            append_imported(&mut dest, pages_root, &new_pages);
            let bytes = save(&mut dest)?;
            Ok(ToolOutput {
                result: json!({
                    "pages": new_pages.len(),
                    "width": base_w,
                    "height": base_h,
                    "orientation": orientation,
                    "fit": fit,
                    "vector": true
                }),
                artifacts: vec![Artifact::new("resized.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "add-pdf-margins" => {
            let (src, _, _) = load_doc(input, opts)?;
            let scale = unit_scale(str_field(input, &["unit"]).unwrap_or("pt"));
            let has_sides = input.get("top").is_some()
                || input.get("right").is_some()
                || input.get("bottom").is_some()
                || input.get("left").is_some();
            let default_m = if has_sides { 0.0 } else { 36.0 };
            let uniform = f64_or(input, "margin", default_m).clamp(0.0, 2000.0) as f32 * scale;
            let top =
                f64_or(input, "top", f64::from(uniform / scale)).clamp(0.0, 2000.0) as f32 * scale;
            let right = f64_or(input, "right", f64::from(uniform / scale)).clamp(0.0, 2000.0)
                as f32
                * scale;
            let bottom = f64_or(input, "bottom", f64::from(uniform / scale)).clamp(0.0, 2000.0)
                as f32
                * scale;
            let left =
                f64_or(input, "left", f64::from(uniform / scale)).clamp(0.0, 2000.0) as f32 * scale;
            let mode = str_field(input, &["mode"]).unwrap_or("expand");

            let src_pages = src.get_pages();
            let target_nums: HashSet<u32> =
                if input.get("pages").is_some() || input.get("range").is_some() {
                    page_numbers(input)?.into_iter().collect()
                } else {
                    src_pages.keys().copied().collect()
                };

            let (mut dest, pages_root, _) = new_pdf()?;
            let mut resource_map = HashMap::new();
            let mut import_map = HashMap::new();
            let mut new_pages = Vec::new();

            for (n, pid) in &src_pages {
                if !target_nums.contains(n) {
                    new_pages.push(import_page(&mut dest, &src, *pid, &mut import_map)?);
                    continue;
                }
                let (fid, src_bbox, src_rot) =
                    page_to_form_xobject(&mut dest, &src, *pid, &mut resource_map)?;
                let rw = (src_bbox[2] - src_bbox[0]).abs().max(1.0);
                let rh = (src_bbox[3] - src_bbox[1]).abs().max(1.0);
                let (eff_w, eff_h) = if src_rot == 90 || src_rot == 270 {
                    (rh, rw)
                } else {
                    (rw, rh)
                };

                let (tw, th, cm) = if matches!(mode, "shrink" | "keep_size" | "fit") {
                    let inner_w = (eff_w - left - right).max(12.0);
                    let inner_h = (eff_h - bottom - top).max(12.0);
                    let cm = form_xobject_cm(
                        src_bbox, src_rot, left, bottom, inner_w, inner_h, "contain",
                    );
                    (eff_w, eff_h, cm)
                } else {
                    // Expand MediaBox (widening width > 600 for standard A4 + margin=36!).
                    let tw = eff_w + left + right;
                    let th = eff_h + top + bottom;
                    let cm =
                        form_xobject_cm(src_bbox, src_rot, left, bottom, eff_w, eff_h, "contain");
                    (tw, th, cm)
                };
                new_pages.push(build_imposition_page(
                    &mut dest,
                    pages_root,
                    tw,
                    th,
                    vec![(fid, cm)],
                    "",
                ));
            }
            append_imported(&mut dest, pages_root, &new_pages);
            let bytes = save(&mut dest)?;
            Ok(ToolOutput {
                result: json!({
                    "pages": new_pages.len(),
                    "margin": uniform,
                    "top": top,
                    "right": right,
                    "bottom": bottom,
                    "left": left,
                    "mode": mode,
                }),
                artifacts: vec![Artifact::new("margins.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "pdf-nup-layout" => {
            let (src, _, _) = load_doc(input, opts)?;
            let src_pages = src.get_pages();
            let selected_nums: Vec<u32> =
                if input.get("pages").is_some() || input.get("range").is_some() {
                    page_numbers(input)?
                } else {
                    src_pages.keys().copied().collect()
                };

            let raw_n = u64_or(input, "n", 2).clamp(2, 16) as u32;
            let (cols, rows, eff_n): (u32, u32, u32) = if let (Some(c), Some(r)) = (
                input.get("cols").and_then(Value::as_u64),
                input.get("rows").and_then(Value::as_u64),
            ) {
                let c = c.clamp(1, 8) as u32;
                let r = r.clamp(1, 8) as u32;
                (c, r, c * r)
            } else {
                match raw_n {
                    2 => (2, 1, 2),
                    3 | 4 => (2, 2, 4),
                    5 | 6 => (3, 2, 6),
                    7..=9 => (3, 3, 9),
                    _ => (4, 4, 16),
                }
            };

            let paper = str_field(input, &["paper_size", "size", "paper"]).unwrap_or("A4");
            let (pw, ph) = paper_size_pts(paper).unwrap_or((595.28, 841.89));
            let orient = str_field(input, &["orientation"]).unwrap_or("auto");
            let (sheet_w, sheet_h) = match orient {
                "landscape" => (pw.max(ph), pw.min(ph)),
                "portrait" => (pw.min(ph), pw.max(ph)),
                _ => {
                    if cols > rows {
                        (pw.max(ph), pw.min(ph))
                    } else {
                        (pw.min(ph), pw.max(ph))
                    }
                }
            };

            let margin = f64_or(input, "margin", 14.0).clamp(0.0, 200.0) as f32;
            let gap = f64_or(input, "gap", 8.0).clamp(0.0, 100.0) as f32;
            let border = bool_or(input, "border", false);
            let direction = str_field(input, &["direction"]).unwrap_or("ltr");

            let usable_w =
                (sheet_w - 2.0 * margin - gap * (cols.saturating_sub(1) as f32)).max(12.0);
            let usable_h =
                (sheet_h - 2.0 * margin - gap * (rows.saturating_sub(1) as f32)).max(12.0);
            let cell_w = usable_w / cols as f32;
            let cell_h = usable_h / rows as f32;

            let (mut dest, pages_root, _) = new_pdf()?;
            let mut resource_map = HashMap::new();
            let mut forms = Vec::new();
            for n in &selected_nums {
                if let Some(&pid) = src_pages.get(n) {
                    forms.push(page_to_form_xobject(
                        &mut dest,
                        &src,
                        pid,
                        &mut resource_map,
                    )?);
                }
            }

            let per_sheet = (cols * rows) as usize;
            let mut sheet_ids = Vec::new();
            for chunk in forms.chunks(per_sheet) {
                let mut placements = Vec::with_capacity(chunk.len());
                let mut extra_ops = String::new();
                for (i, &(fid, bbox, rot)) in chunk.iter().enumerate() {
                    let idx = i as u32;
                    let (col, row) = match direction {
                        "rtl" => ((cols - 1) - (idx % cols), idx / cols),
                        "vertical" => (idx / rows, idx % rows),
                        _ => (idx % cols, idx / cols),
                    };
                    let cx = margin + col as f32 * (cell_w + gap);
                    // Top row = row 0 -> PDF y near sheet_h - margin - cell_h.
                    let cy = sheet_h - margin - (row + 1) as f32 * cell_h - row as f32 * gap;
                    let cm = form_xobject_cm(bbox, rot, cx, cy, cell_w, cell_h, "contain");
                    placements.push((fid, cm));
                    if border {
                        extra_ops.push_str(&format!(
                            "q 0.5 w 0.75 0.78 0.84 RG {cx:.3} {cy:.3} {cell_w:.3} {cell_h:.3} re S Q\n"
                        ));
                    }
                }
                sheet_ids.push(build_imposition_page(
                    &mut dest, pages_root, sheet_w, sheet_h, placements, &extra_ops,
                ));
            }
            let sheets = sheet_ids.len();
            append_imported(&mut dest, pages_root, &sheet_ids);
            let bytes = save(&mut dest)?;
            Ok(ToolOutput {
                result: json!({
                    "pages": forms.len(),
                    "sheets": sheets,
                    "n": eff_n,
                    "cols": cols,
                    "rows": rows,
                    "sheet_width": sheet_w,
                    "sheet_height": sheet_h,
                    "vector": true
                }),
                artifacts: vec![Artifact::new("n-up.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "pdf-booklet-imposition" => {
            let (src, _, _) = load_doc(input, opts)?;
            let src_pages = src.get_pages();
            let selected_nums: Vec<u32> =
                if input.get("pages").is_some() || input.get("range").is_some() {
                    page_numbers(input)?
                } else {
                    src_pages.keys().copied().collect()
                };

            let paper = str_field(input, &["paper_size", "size", "paper"]).unwrap_or("A4");
            let (pw, ph) = paper_size_pts(paper).unwrap_or((595.28, 841.89));
            // Booklet sheets are always landscape so two halves sit side by side.
            let sheet_w = pw.max(ph);
            let sheet_h = pw.min(ph);
            let margin = f64_or(input, "margin", 10.0).clamp(0.0, 200.0) as f32;
            let gutter = f64_or(input, "gutter", 8.0).clamp(0.0, 100.0) as f32;
            let rtl = bool_or(input, "rtl", false);
            let fold_line = bool_or(input, "fold_line", false);
            let sig_size = u64_or(input, "signature_size", 0) as usize;

            let (mut dest, pages_root, _) = new_pdf()?;
            let mut resource_map = HashMap::new();
            let mut forms: Vec<Option<(ObjectId, [f32; 4], i64)>> = Vec::new();
            for n in &selected_nums {
                if let Some(&pid) = src_pages.get(n) {
                    forms.push(Some(page_to_form_xobject(
                        &mut dest,
                        &src,
                        pid,
                        &mut resource_map,
                    )?));
                }
            }
            let total_src = forms.len();
            let chunk_len = if sig_size >= 4 && sig_size.is_multiple_of(4) {
                sig_size
            } else {
                total_src.div_ceil(4).max(1) * 4
            };

            let cell_w = ((sheet_w - 2.0 * margin - gutter) * 0.5).max(12.0);
            let cell_h = (sheet_h - 2.0 * margin).max(12.0);
            let left_x = margin;
            let right_x = margin + cell_w + gutter;
            let cell_y = margin;

            let mut sheet_ids = Vec::new();
            for sig_chunk in forms.chunks(chunk_len) {
                let padded_sig = sig_chunk.len().div_ceil(4).max(1) * 4;
                let mut left = 0usize;
                let mut right = padded_sig - 1;
                let mut idx_in_sig = 0usize;
                while left < right {
                    let base_pair = if idx_in_sig.is_multiple_of(2) {
                        [right, left]
                    } else {
                        [left, right]
                    };
                    let pair = if rtl {
                        [base_pair[1], base_pair[0]]
                    } else {
                        base_pair
                    };

                    let mut placements = Vec::new();
                    for (col, &page_idx) in pair.iter().enumerate() {
                        if let Some(Some((fid, bbox, rot))) = sig_chunk.get(page_idx).copied() {
                            let dx = if col == 0 { left_x } else { right_x };
                            let cm =
                                form_xobject_cm(bbox, rot, dx, cell_y, cell_w, cell_h, "contain");
                            placements.push((fid, cm));
                        }
                    }
                    let extra = if fold_line {
                        let mid_x = sheet_w * 0.5;
                        format!(
                            "q [4 4] 0 d 0.4 w 0.75 0.75 0.75 RG {mid_x:.2} 6 m {mid_x:.2} {:.2} l S Q\n",
                            sheet_h - 6.0
                        )
                    } else {
                        String::new()
                    };
                    sheet_ids.push(build_imposition_page(
                        &mut dest, pages_root, sheet_w, sheet_h, placements, &extra,
                    ));
                    left += 1;
                    right -= 1;
                    idx_in_sig += 1;
                }
            }
            let sheets = sheet_ids.len();
            let padded_total = total_src.div_ceil(4).max(1) * 4;
            append_imported(&mut dest, pages_root, &sheet_ids);
            let bytes = save(&mut dest)?;
            Ok(ToolOutput {
                result: json!({
                    "pages": total_src,
                    "padded_pages": padded_total,
                    "sheets": sheets,
                    "n": 2,
                    "sheet_width": sheet_w,
                    "sheet_height": sheet_h,
                    "rtl": rtl,
                    "vector": true
                }),
                artifacts: vec![Artifact::new("booklet.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        _ => Err(ToolError::new(ErrorCode::NotFound, "unknown layout slug")),
    }
}
