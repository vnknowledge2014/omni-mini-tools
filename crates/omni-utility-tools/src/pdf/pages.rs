//! PDF page manipulation tools: merge, split, interleave, organize, reorder,
//! delete, reverse, duplicate, odd/even split, blank-page removal, rotate,
//! and Vector Form XObject page conversion.

use crate::common::*;
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use omni_utility_core::{Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Cursor, Write as _};

use super::{
    deref_dict, effective_box, effective_rotate, load_doc, merged_page_resources, name_opt,
    new_pdf, op_float, page_numbers, parse_page_list_for_total, save, MAX_PAGE_RANGE,
};

pub(crate) fn import_page(
    dest: &mut Document,
    src: &Document,
    page_id: ObjectId,
    map: &mut HashMap<ObjectId, ObjectId>,
) -> Result<ObjectId> {
    if let Some(&existing) = map.get(&page_id) {
        return Ok(existing);
    }
    let page = src
        .get_object(page_id)
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
    let new_id = dest.add_object(Object::Null);
    map.insert(page_id, new_id);
    let mut visited = HashSet::new();
    visited.insert(page_id);
    let cloned = match page {
        Object::Dictionary(d) => {
            let mut stripped = d.clone();
            stripped.remove(b"Parent");
            let mut nd = lopdf::Dictionary::new();
            for (k, v) in stripped.iter() {
                nd.set(k.clone(), clone_obj(v, src, dest, map, &mut visited, 1)?);
            }
            Object::Dictionary(nd)
        }
        other => clone_obj(other, src, dest, map, &mut visited, 0)?,
    };
    dest.set_object(new_id, cloned);
    Ok(new_id)
}

/// Deep-clone a page with its OWN fresh Page dict and Content stream IDs,
/// while sharing imported font/XObject resources via `shared_map`.
pub(crate) fn clone_page_fresh(
    dest: &mut Document,
    src: &Document,
    page_id: ObjectId,
    shared_map: &mut HashMap<ObjectId, ObjectId>,
) -> Result<ObjectId> {
    let page_dict = src
        .get_dictionary(page_id)
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
    let mut nd = lopdf::Dictionary::new();
    let mut visited = HashSet::new();
    visited.insert(page_id);
    for (k, v) in page_dict.iter() {
        if k.as_slice() == b"Parent" {
            continue;
        }
        if k.as_slice() == b"Contents" {
            let mut content_bytes = src.get_page_content(page_id).unwrap_or_default();
            if !content_bytes.is_empty() && !content_bytes.ends_with(b"\n") {
                content_bytes.push(b'\n');
            }
            let mut st = Stream::new(dictionary! {}, content_bytes);
            let _ = st.compress();
            let cid = dest.add_object(st);
            nd.set("Contents", Object::Reference(cid));
            continue;
        }
        nd.set(
            k.clone(),
            clone_obj(v, src, dest, shared_map, &mut visited, 1)?,
        );
    }
    Ok(dest.add_object(Object::Dictionary(nd)))
}

pub(crate) fn clone_obj(
    obj: &Object,
    src: &Document,
    dest: &mut Document,
    map: &mut HashMap<ObjectId, ObjectId>,
    visited: &mut HashSet<ObjectId>,
    depth: usize,
) -> Result<Object> {
    const MAX_CLONE_DEPTH: usize = 128;
    if depth > MAX_CLONE_DEPTH {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "PDF structure is nested too deeply or contains a cycle",
        ));
    }
    Ok(match obj {
        Object::Reference(id) => {
            if let Some(new) = map.get(id) {
                Object::Reference(*new)
            } else {
                if !visited.insert(*id) {
                    return Err(ToolError::new(
                        ErrorCode::DecodeError,
                        "circular PDF reference detected",
                    ));
                }
                let new_id = dest.add_object(Object::Null);
                map.insert(*id, new_id);
                let target = src
                    .get_object(*id)
                    .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
                let cloned = clone_obj(target, src, dest, map, visited, depth + 1)?;
                dest.set_object(new_id, cloned);
                visited.remove(id);
                Object::Reference(new_id)
            }
        }
        Object::Array(a) => Object::Array(
            a.iter()
                .map(|o| clone_obj(o, src, dest, map, visited, depth + 1))
                .collect::<Result<Vec<_>>>()?,
        ),
        Object::Dictionary(d) => {
            let mut nd = lopdf::Dictionary::new();
            for (k, v) in d.iter() {
                nd.set(k.clone(), clone_obj(v, src, dest, map, visited, depth + 1)?);
            }
            Object::Dictionary(nd)
        }
        Object::Stream(s) => {
            let mut ns = s.clone();
            ns.dict = match clone_obj(
                &Object::Dictionary(s.dict.clone()),
                src,
                dest,
                map,
                visited,
                depth + 1,
            )? {
                Object::Dictionary(d) => d,
                _ => s.dict.clone(),
            };
            Object::Stream(ns)
        }
        other => other.clone(),
    })
}

/// Convert a source page into a reusable Vector Form XObject inside `dest`.
/// Returns `(form_xobj_id, source_box [llx, lly, urx, ury], rotate_deg)`.
pub(crate) fn page_to_form_xobject(
    dest: &mut Document,
    src: &Document,
    page_id: ObjectId,
    resource_map: &mut HashMap<ObjectId, ObjectId>,
) -> Result<(ObjectId, [f32; 4], i64)> {
    let bbox = effective_box(src, page_id, 595.0, 842.0);
    let rot = effective_rotate(src, page_id);

    // Concatenate all page content streams cleanly with newline separation.
    let mut raw_content = Vec::new();
    for sid in src.get_page_contents(page_id) {
        if let Ok(Object::Stream(s)) = src.get_object(sid) {
            let decoded = s
                .decompressed_content()
                .unwrap_or_else(|_| s.content.clone());
            if !decoded.is_empty() {
                if !raw_content.is_empty() && !raw_content.ends_with(b"\n") {
                    raw_content.push(b'\n');
                }
                raw_content.extend_from_slice(&decoded);
            }
        }
    }

    let merged_res = merged_page_resources(src, page_id);
    let mut visited = HashSet::new();
    let cloned_res = clone_obj(
        &Object::Dictionary(merged_res),
        src,
        dest,
        resource_map,
        &mut visited,
        0,
    )?;

    let mut form_dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "FormType" => 1,
        "BBox" => vec![
            Object::Real(bbox[0]),
            Object::Real(bbox[1]),
            Object::Real(bbox[2]),
            Object::Real(bbox[3]),
        ],
        "Resources" => cloned_res,
    };
    form_dict.set("Length", Object::Integer(raw_content.len() as i64));
    let mut form_stream = Stream::new(form_dict, raw_content);
    let _ = form_stream.compress();
    let xobj_id = dest.add_object(form_stream);
    Ok((xobj_id, bbox, rot))
}

/// Compute PDF `cm` matrix `[a, b, c, d, e, f]` placing a Form XObject with `src_bbox`
/// and `src_rot` into target rectangle `(dest_x, dest_y, dest_w, dest_h)`.
pub(crate) fn form_xobject_cm(
    src_bbox: [f32; 4],
    src_rot: i64,
    dest_x: f32,
    dest_y: f32,
    dest_w: f32,
    dest_h: f32,
    fit_mode: &str,
) -> [f32; 6] {
    let bx0 = src_bbox[0];
    let by0 = src_bbox[1];
    let rw = (src_bbox[2] - bx0).abs().max(1.0);
    let rh = (src_bbox[3] - by0).abs().max(1.0);

    let rot = src_rot.rem_euclid(360);
    let (eff_w, eff_h) = if rot == 90 || rot == 270 {
        (rh, rw)
    } else {
        (rw, rh)
    };

    let (sx, sy) = match fit_mode {
        "stretch" | "fill" => (dest_w / eff_w, dest_h / eff_h),
        "cover" => {
            let s = (dest_w / eff_w).max(dest_h / eff_h);
            (s, s)
        }
        _ => {
            let s = (dest_w / eff_w).min(dest_h / eff_h);
            (s, s)
        }
    };

    let drawn_w = eff_w * sx;
    let drawn_h = eff_h * sy;
    let ox = dest_x + (dest_w - drawn_w) * 0.5;
    let oy = dest_y + (dest_h - drawn_h) * 0.5;

    // Matrix M = Translate(ox, oy) * Scale(sx, sy) * RotateShift(rot) * Translate(-bx0, -by0)
    // Where RotateShift maps [0..rw, 0..rh] -> [0..eff_w, 0..eff_h]:
    //   0:   (x, y) -> (x, y)
    //   90:  (x, y) -> (y, rw - x)
    //   180: (x, y) -> (rw - x, rh - y)
    //   270: (x, y) -> (rh - y, x)
    match rot {
        90 => {
            // x' = ox + sx*(y - by0)
            // y' = oy + sy*(rw - (x - bx0)) = oy + sy*(rw + bx0) - sy*x
            [0.0, -sy, sx, 0.0, ox - sx * by0, oy + sy * (rw + bx0)]
        }
        180 => {
            // x' = ox + sx*(rw + bx0 - x), y' = oy + sy*(rh + by0 - y)
            [
                -sx,
                0.0,
                0.0,
                -sy,
                ox + sx * (rw + bx0),
                oy + sy * (rh + by0),
            ]
        }
        270 => {
            // x' = ox + sx*(rh + by0 - y), y' = oy + sy*(x - bx0)
            [0.0, sy, -sx, 0.0, ox + sx * (rh + by0), oy - sy * bx0]
        }
        _ => {
            // x' = ox + sx*(x - bx0), y' = oy + sy*(y - by0)
            [sx, 0.0, 0.0, sy, ox - sx * bx0, oy - sy * by0]
        }
    }
}

pub(crate) fn append_imported(doc: &mut Document, pages_root: ObjectId, imported: &[ObjectId]) {
    let mut kids = doc
        .get_dictionary(pages_root)
        .ok()
        .and_then(|d| d.get(b"Kids").ok())
        .and_then(|o| o.as_array().ok().cloned())
        .unwrap_or_default();
    for id in imported {
        kids.push(Object::Reference(*id));
        if let Ok(page) = doc.get_dictionary_mut(*id) {
            page.set("Parent", Object::Reference(pages_root));
        }
    }
    if let Ok(root) = doc.get_dictionary_mut(pages_root) {
        root.set("Kids", Object::Array(kids.clone()));
        root.set("Count", Object::Integer(kids.len() as i64));
    }
}

pub(crate) fn set_page_order_safe(doc: &mut Document, order: &[u32]) -> Result<usize> {
    let pages = doc.get_pages();
    let total = pages.len() as u32;
    let valid_nums: Vec<u32> = order
        .iter()
        .copied()
        .filter(|&n| n >= 1 && n <= total)
        .collect();

    // Clone duplicate page occurrences so every entry in /Kids has a distinct ObjectId.
    let mut seen_ids: HashSet<ObjectId> = HashSet::new();
    let mut kids: Vec<Object> = Vec::with_capacity(valid_nums.len());
    let mut final_ids: Vec<ObjectId> = Vec::with_capacity(valid_nums.len());
    let mut shared_map = HashMap::new();

    for n in &valid_nums {
        if let Some(&orig_id) = pages.get(n) {
            if seen_ids.insert(orig_id) {
                kids.push(Object::Reference(orig_id));
                final_ids.push(orig_id);
            } else {
                let snapshot = doc.clone();
                let dup_id = clone_page_fresh(doc, &snapshot, orig_id, &mut shared_map)?;
                kids.push(Object::Reference(dup_id));
                final_ids.push(dup_id);
            }
        }
    }

    let root_id = doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .map_err(|_| ToolError::new(ErrorCode::Internal, "PDF is missing catalog"))?;
    let pages_id = doc
        .get_dictionary(root_id)
        .and_then(|d| d.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(|_| ToolError::new(ErrorCode::Internal, "PDF is missing Pages"))?;

    let count = kids.len();
    if let Ok(dict) = doc.get_dictionary_mut(pages_id) {
        dict.set("Kids", Object::Array(kids));
        dict.set("Count", Object::Integer(count as i64));
    }
    for id in final_ids {
        if let Ok(page) = doc.get_dictionary_mut(id) {
            page.set("Parent", Object::Reference(pages_id));
        }
    }
    Ok(count)
}

fn bundle_pdfs_zip(items: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in items {
            zw.start_file(name, opts)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            zw.write_all(data)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
        }
        zw.finish()
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    }
    Ok(buf.into_inner())
}

#[derive(Debug, Clone)]
struct OutlineSpec {
    title: String,
    dest_page: Option<ObjectId>,
    children: Vec<OutlineSpec>,
}

fn collect_outlines_for_import(
    src: &Document,
    page_map: &HashMap<ObjectId, ObjectId>,
    page_id_by_num: &BTreeMap<u32, ObjectId>,
) -> Vec<OutlineSpec> {
    let Ok(cat) = src.catalog() else {
        return Vec::new();
    };
    let Ok(outlines_id) = cat.get(b"Outlines").and_then(Object::as_reference) else {
        return Vec::new();
    };
    let Ok(outlines_dict) = src.get_dictionary(outlines_id) else {
        return Vec::new();
    };
    let Ok(first_id) = outlines_dict.get(b"First").and_then(Object::as_reference) else {
        return Vec::new();
    };
    let mut visited = HashSet::new();
    read_outline_siblings(src, first_id, page_map, page_id_by_num, &mut visited, 0)
}

fn resolve_outline_dest_page(
    src: &Document,
    item: &lopdf::Dictionary,
    page_id_by_num: &BTreeMap<u32, ObjectId>,
) -> Option<ObjectId> {
    if let Ok(dest) = item.get(b"Dest") {
        if let Some(id) = dest_array_page(src, dest, page_id_by_num) {
            return Some(id);
        }
    }
    if let Some(action) = item.get(b"A").ok().and_then(|o| deref_dict(src, o)) {
        if action.get(b"S").ok().and_then(name_opt) == Some("GoTo") {
            if let Ok(d) = action.get(b"D") {
                return dest_array_page(src, d, page_id_by_num);
            }
        }
    }
    None
}

fn dest_array_page(
    src: &Document,
    dest: &Object,
    page_id_by_num: &BTreeMap<u32, ObjectId>,
) -> Option<ObjectId> {
    let arr = match dest {
        Object::Array(a) => a,
        Object::Reference(id) => src.get_object(*id).ok()?.as_array().ok()?,
        _ => return None,
    };
    let first = arr.first()?;
    match first {
        Object::Reference(pid) => Some(*pid),
        Object::Integer(idx) => page_id_by_num.get(&((*idx + 1) as u32)).copied(),
        _ => None,
    }
}

fn read_outline_siblings(
    src: &Document,
    start_id: ObjectId,
    page_map: &HashMap<ObjectId, ObjectId>,
    page_id_by_num: &BTreeMap<u32, ObjectId>,
    visited: &mut HashSet<ObjectId>,
    depth: usize,
) -> Vec<OutlineSpec> {
    if depth > 16 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut cur = Some(start_id);
    while let Some(id) = cur {
        if !visited.insert(id) || out.len() >= 500 {
            break;
        }
        let Ok(d) = src.get_dictionary(id) else {
            break;
        };
        let title = d
            .get(b"Title")
            .ok()
            .and_then(|o| o.as_str().ok())
            .map(super::crypto::decode_pdf_text_string)
            .unwrap_or_default();
        let dest_page = resolve_outline_dest_page(src, d, page_id_by_num)
            .and_then(|src_pid| page_map.get(&src_pid).copied());
        let children = d
            .get(b"First")
            .ok()
            .and_then(|o| o.as_reference().ok())
            .map(|cid| {
                read_outline_siblings(src, cid, page_map, page_id_by_num, visited, depth + 1)
            })
            .unwrap_or_default();
        if !title.is_empty() {
            out.push(OutlineSpec {
                title,
                dest_page,
                children,
            });
        }
        cur = d.get(b"Next").ok().and_then(|o| o.as_reference().ok());
    }
    out
}

fn write_outlines(doc: &mut Document, specs: &[OutlineSpec]) {
    if specs.is_empty() {
        return;
    }
    fn build_level(
        doc: &mut Document,
        parent_id: ObjectId,
        items: &[OutlineSpec],
    ) -> (Option<ObjectId>, Option<ObjectId>, i64) {
        if items.is_empty() {
            return (None, None, 0);
        }
        let ids: Vec<ObjectId> = items.iter().map(|_| doc.add_object(Object::Null)).collect();
        let mut total_count = items.len() as i64;
        for (i, item) in items.iter().enumerate() {
            let mut d = lopdf::Dictionary::new();
            d.set("Title", super::crypto::encode_pdf_text_string(&item.title));
            d.set("Parent", Object::Reference(parent_id));
            if i > 0 {
                d.set("Prev", Object::Reference(ids[i - 1]));
            }
            if i + 1 < ids.len() {
                d.set("Next", Object::Reference(ids[i + 1]));
            }
            if let Some(pid) = item.dest_page {
                d.set(
                    "Dest",
                    Object::Array(vec![Object::Reference(pid), Object::Name(b"Fit".to_vec())]),
                );
            }
            let (first_c, last_c, sub_count) = build_level(doc, ids[i], &item.children);
            if let (Some(fc), Some(lc)) = (first_c, last_c) {
                d.set("First", Object::Reference(fc));
                d.set("Last", Object::Reference(lc));
                d.set("Count", Object::Integer(sub_count));
                total_count += sub_count;
            }
            doc.set_object(ids[i], Object::Dictionary(d));
        }
        (ids.first().copied(), ids.last().copied(), total_count)
    }

    let root_id = doc.add_object(Object::Null);
    let (first, last, count) = build_level(doc, root_id, specs);
    if let (Some(f), Some(l)) = (first, last) {
        doc.set_object(
            root_id,
            Object::Dictionary(dictionary! {
                "Type" => "Outlines",
                "First" => f,
                "Last" => l,
                "Count" => count,
            }),
        );
        if let Ok(cat) = doc.catalog_mut() {
            cat.set("Outlines", Object::Reference(root_id));
        }
    }
}

pub(crate) fn run_pages(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "merge-pdf" => {
            let files = input
                .get("files")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if files.len() < 2 {
                return Err(ToolError::field("files", "at least two PDFs are required"));
            }
            let (mut dest, pages_root, _) = new_pdf()?;
            let mut ordered: Vec<ObjectId> = Vec::new();
            let mut all_outlines: Vec<OutlineSpec> = Vec::new();

            for f in &files {
                let (src, _, _) = load_doc(f, opts)?;
                let src_pages = src.get_pages();
                let total = src_pages.len() as u32;
                let selected: Vec<u32> = if f.get("pages").is_some() || f.get("range").is_some() {
                    parse_page_list_for_total(f, total)?
                } else {
                    src_pages.keys().copied().collect()
                };
                let mut map = HashMap::new();
                for n in selected {
                    if let Some(pid) = src_pages.get(&n) {
                        ordered.push(import_page(&mut dest, &src, *pid, &mut map)?);
                    }
                }
                all_outlines.extend(collect_outlines_for_import(&src, &map, &src_pages));
            }
            append_imported(&mut dest, pages_root, &ordered);
            if bool_or(input, "preserve_outlines", true) {
                write_outlines(&mut dest, &all_outlines);
            }
            Ok(ToolOutput {
                result: json!({
                    "pages": ordered.len(),
                    "files_merged": files.len(),
                    "outlines_preserved": all_outlines.len(),
                }),
                artifacts: vec![Artifact::new(
                    "merged.pdf",
                    "application/pdf",
                    save(&mut dest)?,
                )],
                warnings: vec![],
            })
        }
        "interleave-pdf-pages" => {
            let reverse_back = bool_or(input, "reverse_back", false);
            let files = input
                .get("files")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();

            let (mut dest, pages_root, _) = new_pdf()?;
            let mut all_pages: Vec<Vec<ObjectId>> = Vec::new();

            if files.len() >= 2 {
                for (idx, f) in files.iter().enumerate() {
                    let (src, _, _) = load_doc(f, opts)?;
                    let mut map = HashMap::new();
                    let mut ids = Vec::new();
                    for page_id in src.get_pages().values() {
                        ids.push(import_page(&mut dest, &src, *page_id, &mut map)?);
                    }
                    if reverse_back && idx >= 1 {
                        ids.reverse();
                    }
                    all_pages.push(ids);
                }
            } else {
                // Single-file split-half interleave (when 1 PDF has front half + back half).
                let single_val = if files.len() == 1 { &files[0] } else { input };
                let (src, _, _) = load_doc(single_val, opts)?;
                let mut map = HashMap::new();
                let mut ids = Vec::new();
                for page_id in src.get_pages().values() {
                    ids.push(import_page(&mut dest, &src, *page_id, &mut map)?);
                }
                if ids.len() < 2 {
                    return Err(ToolError::field(
                        "files",
                        "at least two PDFs or one PDF with >= 2 pages is required to interleave",
                    ));
                }
                let mid = ids.len().div_ceil(2);
                let front = ids[..mid].to_vec();
                let mut back = ids[mid..].to_vec();
                if reverse_back {
                    back.reverse();
                }
                all_pages.push(front);
                all_pages.push(back);
            }

            let mut ordered = Vec::new();
            let max = all_pages.iter().map(Vec::len).max().unwrap_or(0);
            for i in 0..max {
                for pages in &all_pages {
                    if let Some(p) = pages.get(i) {
                        ordered.push(*p);
                    }
                }
            }
            append_imported(&mut dest, pages_root, &ordered);
            Ok(ToolOutput {
                result: json!({
                    "pages": ordered.len(),
                    "reverse_back": reverse_back,
                }),
                artifacts: vec![Artifact::new(
                    "interleaved.pdf",
                    "application/pdf",
                    save(&mut dest)?,
                )],
                warnings: vec![],
            })
        }
        "split-pdf" | "extract-pdf-pages" => {
            let (doc, _, _) = load_doc(input, opts)?;
            let src_pages = doc.get_pages();
            let total = src_pages.len() as u32;
            let every_n = u64_or(input, "every_n", 0) as usize;
            let mode = str_field(input, &["mode"])
                .unwrap_or(if every_n > 0 { "every_n" } else { "merge" })
                .to_ascii_lowercase();
            let as_zip = bool_or(input, "as_zip", false) || bool_or(input, "zip", false);

            let pages: Vec<u32> = if input.get("pages").is_some() || input.get("range").is_some() {
                page_numbers(input)?
            } else if matches!(mode.as_str(), "each" | "single" | "every_n" | "every") {
                (1..=total).collect()
            } else {
                return Err(ToolError::field("pages", "missing page list (1-based)"));
            };

            if mode == "delete" {
                let mut out_doc = doc;
                let valid: Vec<u32> = pages
                    .into_iter()
                    .filter(|&n| n >= 1 && n <= total)
                    .collect();
                out_doc.delete_pages(&valid);
                let rem = out_doc.get_pages().len();
                let bytes = save(&mut out_doc)?;
                return Ok(ToolOutput {
                    result: json!({"pages": rem, "deleted": valid.len()}),
                    artifacts: vec![Artifact::new("extracted.pdf", "application/pdf", bytes)],
                    warnings: vec![],
                });
            }

            if matches!(mode.as_str(), "each" | "single" | "every_n" | "every") {
                let chunk_sz = if matches!(mode.as_str(), "each" | "single") {
                    1
                } else {
                    every_n.max(1)
                };
                let valid: Vec<u32> = pages
                    .into_iter()
                    .filter(|&n| n >= 1 && n <= total)
                    .collect();
                if valid.len() > MAX_PAGE_RANGE {
                    return Err(ToolError::new(
                        ErrorCode::LimitExceeded,
                        "page count exceeds the 10,000 limit",
                    ));
                }
                let mut outputs: Vec<(String, Vec<u8>)> = Vec::new();
                for (idx, chunk) in valid.chunks(chunk_sz).enumerate() {
                    let (mut part, root, _) = new_pdf()?;
                    let mut map = HashMap::new();
                    let mut ids = Vec::new();
                    for n in chunk {
                        if let Some(pid) = src_pages.get(n) {
                            ids.push(import_page(&mut part, &doc, *pid, &mut map)?);
                        }
                    }
                    append_imported(&mut part, root, &ids);
                    let fname = if chunk_sz == 1 {
                        format!("page-{}.pdf", chunk[0])
                    } else {
                        format!("part-{}.pdf", idx + 1)
                    };
                    outputs.push((fname, save(&mut part)?));
                }
                let file_count = outputs.len();
                let artifacts = if as_zip && outputs.len() > 1 {
                    let zip_bytes = bundle_pdfs_zip(&outputs)?;
                    vec![Artifact::new(
                        "split-pages.zip",
                        "application/zip",
                        zip_bytes,
                    )]
                } else {
                    outputs
                        .into_iter()
                        .map(|(n, b)| Artifact::new(n, "application/pdf", b))
                        .collect()
                };
                return Ok(ToolOutput {
                    result: json!({"pages": valid.len(), "files": file_count, "mode": mode}),
                    artifacts,
                    warnings: vec![],
                });
            }

            let (mut dest, root, _) = new_pdf()?;
            let mut map = HashMap::new();
            let mut ids = Vec::new();
            for n in pages {
                if let Some(pid) = src_pages.get(&n) {
                    ids.push(import_page(&mut dest, &doc, *pid, &mut map)?);
                }
            }
            append_imported(&mut dest, root, &ids);
            Ok(ToolOutput {
                result: json!({"pages": ids.len()}),
                artifacts: vec![Artifact::new(
                    "extracted.pdf",
                    "application/pdf",
                    save(&mut dest)?,
                )],
                warnings: vec![],
            })
        }
        "reorder-pdf-pages" => {
            let (mut doc, _, _) = load_doc(input, opts)?;
            let order = page_numbers(input)?;
            let count = set_page_order_safe(&mut doc, &order)?;
            let bytes = save(&mut doc)?;
            Ok(ToolOutput {
                result: json!({"pages": count}),
                artifacts: vec![Artifact::new("reordered.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "manage-pdf-pages" => organize_pages(input, opts),
        "delete-pdf-pages" => {
            let (mut doc, _, _) = load_doc(input, opts)?;
            let pages = page_numbers(input)?;
            let total = doc.get_pages().len() as u32;
            let valid: Vec<u32> = pages
                .into_iter()
                .filter(|&n| n >= 1 && n <= total)
                .collect();
            doc.delete_pages(&valid);
            let remaining = doc.get_pages().len();
            let bytes = save(&mut doc)?;
            let mut warnings = Vec::new();
            if remaining == 0 {
                warnings.push("PDF has no pages remaining after deletion".to_owned());
            }
            Ok(ToolOutput {
                result: json!({"deleted": valid.len(), "remaining": remaining}),
                artifacts: vec![Artifact::new("deleted.pdf", "application/pdf", bytes)],
                warnings,
            })
        }
        "reverse-pdf-pages" => {
            let (mut doc, _, _) = load_doc(input, opts)?;
            let mut pages: Vec<u32> = doc.get_pages().keys().copied().collect();
            pages.reverse();
            let count = set_page_order_safe(&mut doc, &pages)?;
            let bytes = save(&mut doc)?;
            Ok(ToolOutput {
                result: json!({"pages": count}),
                artifacts: vec![Artifact::new("reversed.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "duplicate-pdf-pages" => {
            let (doc, _, _) = load_doc(input, opts)?;
            let src_pages = doc.get_pages();
            let total = src_pages.len() as u32;
            let pages: Vec<u32> = if input.get("pages").is_some() || input.get("range").is_some() {
                page_numbers(input)?
            } else {
                (1..=total).collect()
            };
            let times = u64_or(input, "times", 2).clamp(1, 20) as usize;
            let mode = str_field(input, &["mode"]).unwrap_or("per_page");

            let (mut dest, root, _) = new_pdf()?;
            let mut shared_map = HashMap::new();
            let mut ids = Vec::new();

            if matches!(mode, "whole" | "document" | "all") {
                for _ in 0..times {
                    for &n in &pages {
                        if let Some(&pid) = src_pages.get(&n) {
                            ids.push(clone_page_fresh(&mut dest, &doc, pid, &mut shared_map)?);
                        }
                    }
                }
            } else {
                for &n in &pages {
                    if let Some(&pid) = src_pages.get(&n) {
                        for _ in 0..times {
                            ids.push(clone_page_fresh(&mut dest, &doc, pid, &mut shared_map)?);
                        }
                    }
                }
            }
            append_imported(&mut dest, root, &ids);
            Ok(ToolOutput {
                result: json!({"pages": ids.len(), "times": times, "mode": mode}),
                artifacts: vec![Artifact::new(
                    "duplicated.pdf",
                    "application/pdf",
                    save(&mut dest)?,
                )],
                warnings: vec![],
            })
        }
        "split-pdf-odd-even" => {
            let (doc, _, _) = load_doc(input, opts)?;
            let mode = str_field(input, &["mode"]).unwrap_or_else(|| {
                if bool_or(input, "odd", true) {
                    "odd"
                } else {
                    "even"
                }
            });
            let src_pages = doc.get_pages();
            if matches!(mode, "both" | "split" | "all") {
                let odd_nums: Vec<u32> = src_pages.keys().copied().filter(|n| n % 2 == 1).collect();
                let even_nums: Vec<u32> =
                    src_pages.keys().copied().filter(|n| n % 2 == 0).collect();

                let build_sub = |nums: &[u32]| -> Result<Vec<u8>> {
                    let (mut dest, root, _) = new_pdf()?;
                    let mut map = HashMap::new();
                    let mut ids = Vec::new();
                    for n in nums {
                        if let Some(pid) = src_pages.get(n) {
                            ids.push(import_page(&mut dest, &doc, *pid, &mut map)?);
                        }
                    }
                    append_imported(&mut dest, root, &ids);
                    save(&mut dest)
                };
                let odd_bytes = build_sub(&odd_nums)?;
                let even_bytes = build_sub(&even_nums)?;
                let as_zip = bool_or(input, "as_zip", false) || bool_or(input, "zip", false);
                let artifacts = if as_zip {
                    let z = bundle_pdfs_zip(&[
                        ("odd.pdf".to_owned(), odd_bytes),
                        ("even.pdf".to_owned(), even_bytes),
                    ])?;
                    vec![Artifact::new("odd-even.zip", "application/zip", z)]
                } else {
                    vec![
                        Artifact::new("odd.pdf", "application/pdf", odd_bytes),
                        Artifact::new("even.pdf", "application/pdf", even_bytes),
                    ]
                };
                return Ok(ToolOutput {
                    result: json!({
                        "mode": "both",
                        "odd_pages": odd_nums.len(),
                        "even_pages": even_nums.len(),
                        "pages": odd_nums.len() + even_nums.len(),
                    }),
                    artifacts,
                    warnings: vec![],
                });
            }

            let odd = mode != "even" && bool_or(input, "odd", true);
            let pages: Vec<u32> = src_pages
                .keys()
                .copied()
                .filter(|n| if odd { n % 2 == 1 } else { n % 2 == 0 })
                .collect();
            let (mut dest, root, _) = new_pdf()?;
            let mut map = HashMap::new();
            let mut ids = Vec::new();
            for n in pages {
                if let Some(pid) = src_pages.get(&n) {
                    ids.push(import_page(&mut dest, &doc, *pid, &mut map)?);
                }
            }
            append_imported(&mut dest, root, &ids);
            Ok(ToolOutput {
                result: json!({"pages": ids.len(), "odd": odd}),
                artifacts: vec![Artifact::new(
                    "pages.pdf",
                    "application/pdf",
                    save(&mut dest)?,
                )],
                warnings: vec![],
            })
        }
        "remove-blank-pdf-pages" => remove_blank_pages(input, opts),
        "rotate-pdf-pages" => {
            let (mut doc, _, _) = load_doc(input, opts)?;
            let map = doc.get_pages();
            let total = map.len() as u32;
            let pages: Vec<u32> = if input.get("pages").is_some() || input.get("range").is_some() {
                page_numbers(input)?
            } else {
                (1..=total).collect()
            };
            let delta = parse_signed_i64(input, "degrees", 90);
            let snapped = ((delta as f64 / 90.0).round() as i64) * 90;
            let mut rotated = 0usize;
            for n in &pages {
                if let Some(&id) = map.get(n) {
                    let cur = effective_rotate(&doc, id);
                    let next = (cur + snapped).rem_euclid(360);
                    if let Ok(d) = doc.get_dictionary_mut(id) {
                        d.set("Rotate", Object::Integer(next));
                        rotated += 1;
                    }
                }
            }
            let bytes = save(&mut doc)?;
            Ok(ToolOutput {
                result: json!({"rotated": rotated, "degrees": snapped}),
                artifacts: vec![Artifact::new("rotated.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        _ => Err(ToolError::new(ErrorCode::NotFound, "unknown pages slug")),
    }
}

pub(crate) fn parse_signed_i64(input: &Value, key: &str, default: i64) -> i64 {
    input
        .get(key)
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_f64().map(|f| f.round() as i64))
                .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        })
        .unwrap_or(default)
}

fn organize_pages(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (mut doc, _, _) = load_doc(input, opts)?;
    let mut ops_applied = 0usize;

    // 1. Explicit actions pipeline if provided.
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
                    ops_applied += 1;
                }
                "rotate" => {
                    let map = doc.get_pages();
                    let total = map.len() as u32;
                    let pages = if act.get("pages").is_some() || act.get("range").is_some() {
                        page_numbers(act)?
                    } else {
                        (1..=total).collect()
                    };
                    let delta = parse_signed_i64(act, "degrees", 90);
                    let snapped = ((delta as f64 / 90.0).round() as i64) * 90;
                    for n in pages {
                        if let Some(&id) = map.get(&n) {
                            let cur = effective_rotate(&doc, id);
                            let next = (cur + snapped).rem_euclid(360);
                            if let Ok(d) = doc.get_dictionary_mut(id) {
                                d.set("Rotate", Object::Integer(next));
                            }
                        }
                    }
                    ops_applied += 1;
                }
                "delete" => {
                    let pages = page_numbers(act)?;
                    let total = doc.get_pages().len() as u32;
                    let valid: Vec<u32> = pages
                        .into_iter()
                        .filter(|&n| n >= 1 && n <= total)
                        .collect();
                    doc.delete_pages(&valid);
                    ops_applied += 1;
                }
                "duplicate" => {
                    let map = doc.get_pages();
                    let total = map.len() as u32;
                    let page_n = u64_or(act, "page", 1) as u32;
                    let times = u64_or(act, "times", 1).clamp(1, 20) as usize;
                    if page_n >= 1 && page_n <= total {
                        let mut order: Vec<u32> = Vec::new();
                        for n in 1..=total {
                            order.push(n);
                            if n == page_n {
                                for _ in 0..times {
                                    order.push(n);
                                }
                            }
                        }
                        set_page_order_safe(&mut doc, &order)?;
                    }
                    ops_applied += 1;
                }
                "insert_blank" => {
                    let after = u64_or(act, "after", 0) as usize;
                    let bw = f64_or(act, "width", 595.28).clamp(36.0, 14400.0) as f32;
                    let bh = f64_or(act, "height", 841.89).clamp(36.0, 14400.0) as f32;
                    insert_blank_page(&mut doc, after, bw, bh)?;
                    ops_applied += 1;
                }
                "merge" => {
                    let (extra, _, _) = load_doc(act, opts)?;
                    let pages_root = doc
                        .catalog()
                        .and_then(|c| c.get(b"Pages"))
                        .and_then(Object::as_reference)
                        .map_err(|_| ToolError::new(ErrorCode::Internal, "PDF is missing Pages"))?;
                    let mut map = HashMap::new();
                    let mut imported = Vec::new();
                    for pid in extra.get_pages().values() {
                        imported.push(import_page(&mut doc, &extra, *pid, &mut map)?);
                    }
                    append_imported(&mut doc, pages_root, &imported);
                    ops_applied += 1;
                }
                _ => {}
            }
        }
    } else {
        // 2. Declarative organize fields (order/pages + delete + rotations + insert_blank_after).
        if input.get("pages").is_some()
            || input.get("order").is_some()
            || input.get("range").is_some()
        {
            let order_val = if input.get("order").is_some() {
                json!({ "pages": input["order"] })
            } else {
                input.clone()
            };
            let order = page_numbers(&order_val)?;
            set_page_order_safe(&mut doc, &order)?;
            ops_applied += 1;
        }
        if let Some(rot_obj) = input.get("rotations").and_then(Value::as_object) {
            let map = doc.get_pages();
            for (k, v) in rot_obj {
                if let (Ok(pn), Some(deg)) = (k.parse::<u32>(), v.as_i64()) {
                    if let Some(&id) = map.get(&pn) {
                        let cur = effective_rotate(&doc, id);
                        let next = (cur + deg).rem_euclid(360);
                        if let Ok(d) = doc.get_dictionary_mut(id) {
                            d.set("Rotate", Object::Integer(next));
                        }
                    }
                }
            }
            ops_applied += 1;
        }
        if let Some(del_arr) = input.get("delete").and_then(Value::as_array) {
            let dels: Vec<u32> = del_arr
                .iter()
                .filter_map(|v| v.as_u64().map(|n| n as u32))
                .collect();
            if !dels.is_empty() {
                doc.delete_pages(&dels);
                ops_applied += 1;
            }
        }
        if let Some(blanks) = input.get("insert_blank_after").and_then(Value::as_array) {
            let mut positions: Vec<usize> = blanks
                .iter()
                .filter_map(|v| v.as_u64().map(|n| n as usize))
                .collect();
            positions.sort_unstable_by(|a, b| b.cmp(a));
            for pos in positions {
                insert_blank_page(&mut doc, pos, 595.28, 841.89)?;
            }
            ops_applied += 1;
        }
    }

    let final_count = doc.get_pages().len();
    let bytes = save(&mut doc)?;
    Ok(ToolOutput {
        result: json!({"pages": final_count, "operations_applied": ops_applied}),
        artifacts: vec![Artifact::new("organized.pdf", "application/pdf", bytes)],
        warnings: vec![],
    })
}

pub(crate) fn insert_blank_page(
    doc: &mut Document,
    after_page_index: usize,
    width: f32,
    height: f32,
) -> Result<()> {
    let root_id = doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .map_err(|_| ToolError::new(ErrorCode::Internal, "PDF is missing catalog"))?;
    let pages_id = doc
        .get_dictionary(root_id)
        .and_then(|d| d.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(|_| ToolError::new(ErrorCode::Internal, "PDF is missing Pages"))?;
    let blank_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![Object::Real(0.0), Object::Real(0.0), Object::Real(width), Object::Real(height)],
    });
    let page_map = doc.get_pages();
    let mut kids: Vec<Object> = page_map.values().map(|id| Object::Reference(*id)).collect();
    let insert_at = after_page_index.min(kids.len());
    kids.insert(insert_at, Object::Reference(blank_id));
    let count = kids.len() as i64;
    if let Ok(pd) = doc.get_dictionary_mut(pages_id) {
        pd.set("Kids", Object::Array(kids));
        pd.set("Count", Object::Integer(count));
    }
    Ok(())
}

fn remove_blank_pages(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (mut doc, data, was_enc) = load_doc(input, opts)?;
    let threshold = f64_or(input, "threshold", 0.005).clamp(0.0, 0.5) as f32;
    let white_cutoff = u64_or(input, "white_cutoff", 245).clamp(180, 255) as u8;
    let dry_run = bool_or(input, "dry_run", false);

    let clean_bytes = if was_enc { save(&mut doc)? } else { data };
    let pages_map = doc.get_pages();

    // Try PDFium pixel scan for all pages first (catches scanned blank pages and empty white fills!).
    let rendered_ratios: HashMap<u32, f32> = compute_page_ink_ratios(&clean_bytes, white_cutoff);

    let mut blank = Vec::new();
    for (n, id) in &pages_map {
        let is_blank = if let Some(&ratio) = rendered_ratios.get(n) {
            ratio <= threshold
        } else {
            // Fallback when PDFium is unavailable: inspect content stream operators + embedded images!
            is_page_blank_static(&doc, *id, threshold, white_cutoff)
        };
        if is_blank {
            blank.push(*n);
        }
    }

    if dry_run {
        return Ok(ToolOutput::json(json!({
            "blank_pages": blank,
            "count": blank.len(),
            "total_pages": pages_map.len(),
            "threshold": threshold,
        })));
    }

    doc.delete_pages(&blank);
    let remaining = doc.get_pages().len();
    let bytes = save(&mut doc)?;
    Ok(ToolOutput {
        result: json!({
            "removed": blank.len(),
            "pages": blank,
            "remaining": remaining,
            "threshold": threshold,
        }),
        artifacts: vec![Artifact::new("cleaned.pdf", "application/pdf", bytes)],
        warnings: vec![],
    })
}

fn compute_page_ink_ratios(pdf_bytes: &[u8], white_cutoff: u8) -> HashMap<u32, f32> {
    use pdfium_render::prelude::*;
    let mut map = HashMap::new();
    let Ok(pdfium) = super::render::pdfium() else {
        return map;
    };
    let Ok(doc) = pdfium.load_pdf_from_byte_slice(pdf_bytes, None) else {
        return map;
    };
    let total = doc.pages().len();
    for idx in 0..total {
        let Ok(page) = doc.pages().get(idx) else {
            continue;
        };
        let cfg = PdfRenderConfig::new()
            .set_target_width(144)
            .set_maximum_height(200);
        let Ok(rendered) = page.render_with_config(&cfg) else {
            continue;
        };
        let img = rendered.as_image().to_rgb8();
        let px_total = (img.width() as usize * img.height() as usize).max(1);
        let non_white = img
            .pixels()
            .filter(|p| p.0[0] < white_cutoff || p.0[1] < white_cutoff || p.0[2] < white_cutoff)
            .count();
        map.insert(u32::from(idx) + 1, non_white as f32 / px_total as f32);
    }
    map
}

fn is_page_blank_static(
    doc: &Document,
    page_id: ObjectId,
    threshold: f32,
    white_cutoff: u8,
) -> bool {
    let raw = doc.get_page_content(page_id).unwrap_or_default();
    if raw.iter().all(|b| b.is_ascii_whitespace()) {
        return true;
    }
    let Ok(content) = doc.get_and_decode_page_content(page_id) else {
        return false;
    };
    let mut has_drawing = false;
    let mut used_xobjs: Vec<Vec<u8>> = Vec::new();
    let mut has_non_white_fill = false;
    let mut cur_rgb = [0.0f32; 3];

    for op in &content.operations {
        match op.operator.as_str() {
            "rg" if op.operands.len() >= 3 => {
                if let (Some(r), Some(g), Some(b)) = (
                    op_float(&op.operands[0]),
                    op_float(&op.operands[1]),
                    op_float(&op.operands[2]),
                ) {
                    cur_rgb = [r, g, b];
                }
            }
            "g" if !op.operands.is_empty() => {
                if let Some(g) = op_float(&op.operands[0]) {
                    cur_rgb = [g, g, g];
                }
            }
            "Tj" | "TJ" | "'" | "\"" => {
                let non_ws = match op.operator.as_str() {
                    "TJ" => op
                        .operands
                        .first()
                        .and_then(|o| o.as_array().ok())
                        .is_some_and(|a| {
                            a.iter().any(|x| {
                                x.as_str()
                                    .is_ok_and(|b| b.iter().any(|c| !c.is_ascii_whitespace()))
                            })
                        }),
                    "\"" => op
                        .operands
                        .get(2)
                        .and_then(|o| o.as_str().ok())
                        .is_some_and(|b| b.iter().any(|c| !c.is_ascii_whitespace())),
                    _ => op
                        .operands
                        .first()
                        .and_then(|o| o.as_str().ok())
                        .is_some_and(|b| b.iter().any(|c| !c.is_ascii_whitespace())),
                };
                if non_ws {
                    has_drawing = true;
                    has_non_white_fill = true;
                }
            }
            "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "S" | "s" => {
                if cur_rgb[0] < 0.98 || cur_rgb[1] < 0.98 || cur_rgb[2] < 0.98 {
                    has_non_white_fill = true;
                }
                has_drawing = true;
            }
            "sh" => {
                has_drawing = true;
                has_non_white_fill = true;
            }
            "Do" => {
                if let Some(name) = op.operands.first().and_then(|o| o.as_name().ok()) {
                    used_xobjs.push(name.to_vec());
                }
                has_drawing = true;
            }
            _ => {}
        }
    }

    if !has_drawing {
        return true;
    }
    if has_non_white_fill {
        return false;
    }

    // If page only drew XObjects (e.g. a scanned image!), decode them and check ink ratio!
    if !used_xobjs.is_empty() {
        let res = merged_page_resources(doc, page_id);
        if let Some(xdict) = res.get(b"XObject").ok().and_then(|o| deref_dict(doc, o)) {
            for xname in &used_xobjs {
                if let Ok(xid) = xdict.get(xname).and_then(Object::as_reference) {
                    if let Ok(Object::Stream(s)) = doc.get_object(xid) {
                        if s.dict.get(b"Subtype").ok().and_then(name_opt) == Some("Image") {
                            if let Ok(img) = super::render::decode_pdf_image_to_dynamic(doc, s) {
                                let rgb = img.to_rgb8();
                                let total = (rgb.width() as usize * rgb.height() as usize).max(1);
                                let ink = rgb
                                    .pixels()
                                    .filter(|p| {
                                        p.0[0] < white_cutoff
                                            || p.0[1] < white_cutoff
                                            || p.0[2] < white_cutoff
                                    })
                                    .count();
                                if (ink as f32 / total as f32) > threshold {
                                    return false;
                                }
                            } else {
                                return false;
                            }
                        } else {
                            return false;
                        }
                    }
                }
            }
            return true;
        }
    }
    false
}
