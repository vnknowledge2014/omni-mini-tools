//! PDF tools: page operations, metadata, inspection, text/image extraction,
//! rendering, document creation, stamps, layout, encryption, and editing.

mod create;
mod crypto;
mod edit;
mod font;
mod inspect;
mod layout;
mod pages;
mod render;

use crate::common::*;
use lopdf::{dictionary, Document, Object, ObjectId};
use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::Value;
use std::collections::HashSet;

pub const SLUGS: &[&str] = &[
    "gop-pdf",
    "tach-pdf",
    "quan-ly-trang-pdf",
    "sap-xep-trang-pdf",
    "xoa-trang-pdf",
    "trich-trang-pdf",
    "xoay-trang-pdf",
    "dao-nguoc-trang-pdf",
    "nhan-ban-trang-pdf",
    "tach-trang-chan-le-pdf",
    "xoa-trang-trong-pdf",
    "xen-ke-trang-pdf",
    "nen-pdf",
    "so-sanh-pdf",
    "chinh-sua-pdf",
    "chu-thich-pdf",
    "ky-ten-pdf",
    "che-thong-tin-pdf",
    "dat-mat-khau-pdf",
    "go-mat-khau-pdf",
    "gioi-han-quyen-pdf",
    "doi-mat-khau-pdf",
    "xoa-metadata-pdf",
    "lam-phang-pdf",
    "dem-trang-pdf",
    "kich-thuoc-trang-pdf",
    "phien-ban-pdf",
    "cau-truc-pdf",
    "phong-chu-pdf",
    "phan-tich-dung-luong-pdf",
    "soi-doi-tuong-pdf",
    "kiem-tra-mau-pdf",
    "tep-dinh-kem-pdf",
    "pdf-sang-jpg",
    "pdf-sang-png",
    "pdf-sang-webp",
    "chup-trang-pdf",
    "trich-anh-tu-pdf",
    "pdf-sang-van-ban",
    "pdf-sang-html",
    "dem-tu-pdf",
    "danh-so-trang-pdf",
    "dau-trang-chan-trang-pdf",
    "danh-so-bates-pdf",
    "dong-dau-ngay-pdf",
    "chen-watermark-pdf",
    "cat-le-pdf",
    "doi-kho-giay-pdf",
    "them-le-pdf",
    "ghep-nhieu-trang-1-to-pdf",
    "in-booklet-pdf",
    "van-ban-sang-pdf",
    "markdown-sang-pdf",
    "html-sang-pdf",
    "word-sang-pdf",
    "powerpoint-sang-pdf",
    "bo-cong-cu-pdf",
    "doc-pdf",
    "trinh-chieu-pdf",
    "pdf-thanh-anh",
    "anh-sang-pdf",
];

pub(crate) const MAX_PAGE_RANGE: usize = 10_000;
pub(crate) const MAX_DPI: u64 = 600;
pub(crate) const MAX_OOXML_BYTES: usize = 32 * 1024 * 1024;
pub(crate) const PT_TO_MM: f32 = 25.4 / 72.0;

pub(crate) fn name_opt(o: &Object) -> Option<&str> {
    o.as_name().ok().and_then(|b| std::str::from_utf8(b).ok())
}

pub(crate) fn op_float(obj: &Object) -> Option<f32> {
    obj.as_float()
        .ok()
        .or_else(|| obj.as_i64().ok().map(|v| v as f32))
}

pub(crate) fn deref_dict<'a>(doc: &'a Document, obj: &'a Object) -> Option<&'a lopdf::Dictionary> {
    match obj {
        Object::Dictionary(d) => Some(d),
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => None,
    }
}

pub(crate) fn load_doc(input: &Value, opts: &ExecuteOptions) -> Result<(Document, Vec<u8>, bool)> {
    let data = bytes(input, opts)?;
    let mut doc = Document::load_mem(&data)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("PDF không hợp lệ: {e}")))?;
    let mut was_encrypted = false;
    if doc.trailer.get(b"Encrypt").is_ok() {
        was_encrypted = true;
        if let Some(pw) = str_field(
            input,
            &[
                "old_password",
                "current_password",
                "password",
                "owner_password",
                "user_password",
            ],
        ) {
            crypto::decrypt_document(&mut doc, pw)?;
        } else {
            // Owner-restricted PDFs use an empty user password "" — auto-try it first.
            crypto::decrypt_document(&mut doc, "")
                .map_err(|_| ToolError::field("password", "PDF đã mã hoá; cần mật khẩu"))?;
        }
    }
    Ok((doc, data, was_encrypted))
}

pub(crate) fn save(doc: &mut Document) -> Result<Vec<u8>> {
    doc.prune_objects();
    doc.renumber_objects();
    save_raw(doc)
}

pub(crate) fn save_raw(doc: &mut Document) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("PDF save: {e}")))?;
    Ok(out)
}

pub(crate) fn new_pdf() -> Result<(Document, ObjectId, ObjectId)> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.add_object(
        dictionary! { "Type" => "Pages", "Kids" => Object::Array(vec![]), "Count" => 0 },
    );
    let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog_id);
    Ok((doc, pages_id, catalog_id))
}

pub(crate) fn page_numbers(input: &Value) -> Result<Vec<u32>> {
    if let Some(arr) = input.get("pages").and_then(Value::as_array) {
        if arr.len() > MAX_PAGE_RANGE {
            return Err(ToolError::new(
                ErrorCode::LimitExceeded,
                "số trang vượt giới hạn 10.000",
            ));
        }
        return Ok(arr
            .iter()
            .filter_map(|v| v.as_u64().map(|n| n as u32))
            .collect());
    }
    if let Some(s) = str_field(input, &["pages", "range"]) {
        return parse_page_range_str(s);
    }
    Err(ToolError::field("pages", "thiếu danh sách trang (1-based)"))
}

pub(crate) fn parse_page_list_for_total(input: &Value, total: u32) -> Result<Vec<u32>> {
    let list = page_numbers(input)?;
    Ok(list.into_iter().filter(|&n| n >= 1 && n <= total).collect())
}

fn parse_page_range_str(s: &str) -> Result<Vec<u32>> {
    let mut out = Vec::new();
    for part in s.split(',') {
        let part = part.trim();
        if let Some((a, b)) = part.split_once('-') {
            if let (Ok(a), Ok(b)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) {
                if a == 0 || b < a {
                    return Err(ToolError::field("pages", "khoảng trang không hợp lệ"));
                }
                let count = (b - a) as usize + 1;
                if count > MAX_PAGE_RANGE || out.len().saturating_add(count) > MAX_PAGE_RANGE {
                    return Err(ToolError::new(
                        ErrorCode::LimitExceeded,
                        "khoảng trang vượt giới hạn 10.000",
                    ));
                }
                out.extend(a..=b);
            }
        } else if let Ok(n) = part.parse::<u32>() {
            if out.len() >= MAX_PAGE_RANGE {
                return Err(ToolError::new(
                    ErrorCode::LimitExceeded,
                    "số trang vượt giới hạn 10.000",
                ));
            }
            if n > 0 {
                out.push(n);
            }
        }
    }
    if out.is_empty() {
        Err(ToolError::field("pages", "thiếu danh sách trang (1-based)"))
    } else {
        Ok(out)
    }
}

fn inherited_attr<'a>(doc: &'a Document, page_id: ObjectId, key: &[u8]) -> Option<&'a Object> {
    let mut cur = Some(page_id);
    let mut seen = HashSet::new();
    while let Some(id) = cur {
        if !seen.insert(id) {
            break;
        }
        let Ok(d) = doc.get_dictionary(id) else {
            break;
        };
        if let Ok(val) = d.get(key) {
            return Some(val);
        }
        cur = d.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
    }
    None
}

fn parse_box_array(doc: &Document, obj: &Object) -> Option<[f32; 4]> {
    let arr = match obj {
        Object::Array(a) => a,
        Object::Reference(id) => doc.get_object(*id).ok()?.as_array().ok()?,
        _ => return None,
    };
    let vals: Vec<f32> = arr.iter().filter_map(op_float).collect();
    if vals.len() == 4 {
        Some([
            vals[0].min(vals[2]),
            vals[1].min(vals[3]),
            vals[0].max(vals[2]),
            vals[1].max(vals[3]),
        ])
    } else {
        None
    }
}

pub(crate) fn page_mediabox(
    doc: &Document,
    page_id: ObjectId,
    default_w: f32,
    default_h: f32,
) -> [f32; 4] {
    inherited_attr(doc, page_id, b"MediaBox")
        .and_then(|o| parse_box_array(doc, o))
        .unwrap_or([0.0, 0.0, default_w, default_h])
}

pub(crate) fn effective_box(
    doc: &Document,
    page_id: ObjectId,
    default_w: f32,
    default_h: f32,
) -> [f32; 4] {
    if let Some(cb) = inherited_attr(doc, page_id, b"CropBox").and_then(|o| parse_box_array(doc, o))
    {
        return cb;
    }
    page_mediabox(doc, page_id, default_w, default_h)
}

pub(crate) fn effective_rotate(doc: &Document, page_id: ObjectId) -> i64 {
    inherited_attr(doc, page_id, b"Rotate")
        .and_then(|o| o.as_i64().ok())
        .map(|v| v.rem_euclid(360))
        .unwrap_or(0)
}

pub(crate) fn merged_page_resources(doc: &Document, page_id: ObjectId) -> lopdf::Dictionary {
    let mut chain: Vec<&lopdf::Dictionary> = Vec::new();
    let mut cur = Some(page_id);
    let mut seen = HashSet::new();
    while let Some(id) = cur {
        if !seen.insert(id) {
            break;
        }
        let Ok(d) = doc.get_dictionary(id) else {
            break;
        };
        if let Some(rd) = d.get(b"Resources").ok().and_then(|o| deref_dict(doc, o)) {
            chain.push(rd);
        }
        cur = d.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
    }
    // Apply from root ancestor down to page so child keys override parent keys.
    let mut merged = lopdf::Dictionary::new();
    for rd in chain.into_iter().rev() {
        for (k, v) in rd.iter() {
            if let Some(sub_new) = deref_dict(doc, v) {
                if let Some(sub_old) = merged.get(k).ok().and_then(|o| o.as_dict().ok()).cloned() {
                    let mut combined = sub_old;
                    for (sk, sv) in sub_new.iter() {
                        combined.set(sk.clone(), sv.clone());
                    }
                    merged.set(k.clone(), Object::Dictionary(combined));
                    continue;
                }
                merged.set(k.clone(), Object::Dictionary(sub_new.clone()));
            } else {
                merged.set(k.clone(), v.clone());
            }
        }
    }
    merged
}

pub(crate) fn parse_hex_color(hex: &str, default: [f32; 3]) -> [f32; 3] {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 3 {
        let r = u8::from_str_radix(&s[0..1], 16).ok().map(|v| v * 17);
        let g = u8::from_str_radix(&s[1..2], 16).ok().map(|v| v * 17);
        let b = u8::from_str_radix(&s[2..3], 16).ok().map(|v| v * 17);
        if let (Some(r), Some(g), Some(b)) = (r, g, b) {
            return [
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
            ];
        }
    } else if s.len() >= 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok();
        let g = u8::from_str_radix(&s[2..4], 16).ok();
        let b = u8::from_str_radix(&s[4..6], 16).ok();
        if let (Some(r), Some(g), Some(b)) = (r, g, b) {
            return [
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
            ];
        }
    }
    default
}

pub(crate) fn paper_size_pts(name: &str) -> Option<(f32, f32)> {
    match name.trim().to_ascii_lowercase().as_str() {
        "a3" => Some((841.89, 1190.55)),
        "a4" => Some((595.28, 841.89)),
        "a5" => Some((419.53, 595.28)),
        "b5" => Some((498.90, 708.66)),
        "letter" => Some((612.0, 792.0)),
        "legal" => Some((612.0, 1008.0)),
        "tabloid" => Some((792.0, 1224.0)),
        _ => None,
    }
}

pub(crate) fn unit_scale(unit: &str) -> f32 {
    match unit.trim().to_ascii_lowercase().as_str() {
        "mm" => 72.0 / 25.4,
        "cm" => 72.0 / 2.54,
        "in" | "inch" | "inches" => 72.0,
        _ => 1.0,
    }
}

/// Run a PDF tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "gop-pdf"
        | "xen-ke-trang-pdf"
        | "tach-pdf"
        | "trich-trang-pdf"
        | "quan-ly-trang-pdf"
        | "sap-xep-trang-pdf"
        | "xoa-trang-pdf"
        | "dao-nguoc-trang-pdf"
        | "nhan-ban-trang-pdf"
        | "tach-trang-chan-le-pdf"
        | "xoa-trang-trong-pdf"
        | "xoay-trang-pdf" => pages::run_pages(slug, input, opts),

        "cat-le-pdf"
        | "doi-kho-giay-pdf"
        | "them-le-pdf"
        | "ghep-nhieu-trang-1-to-pdf"
        | "in-booklet-pdf" => layout::run_layout(slug, input, opts),

        "go-mat-khau-pdf" | "dat-mat-khau-pdf" | "gioi-han-quyen-pdf" | "doi-mat-khau-pdf"
        | "xoa-metadata-pdf" | "lam-phang-pdf" => crypto::run_security(slug, input, opts),

        "van-ban-sang-pdf"
        | "markdown-sang-pdf"
        | "html-sang-pdf"
        | "word-sang-pdf"
        | "powerpoint-sang-pdf"
        | "anh-sang-pdf" => create::run_create(slug, input, opts),

        "chinh-sua-pdf"
        | "chu-thich-pdf"
        | "ky-ten-pdf"
        | "che-thong-tin-pdf"
        | "danh-so-trang-pdf"
        | "dau-trang-chan-trang-pdf"
        | "danh-so-bates-pdf"
        | "dong-dau-ngay-pdf"
        | "chen-watermark-pdf" => edit::run_edit(slug, input, opts),

        "nen-pdf"
        | "dem-trang-pdf"
        | "kich-thuoc-trang-pdf"
        | "phien-ban-pdf"
        | "cau-truc-pdf"
        | "soi-doi-tuong-pdf"
        | "phong-chu-pdf"
        | "phan-tich-dung-luong-pdf"
        | "kiem-tra-mau-pdf"
        | "tep-dinh-kem-pdf"
        | "so-sanh-pdf"
        | "bo-cong-cu-pdf"
        | "trinh-chieu-pdf"
        | "doc-pdf" => inspect::run_inspect(slug, input, opts),

        "pdf-sang-jpg" | "pdf-sang-png" | "pdf-sang-webp" | "chup-trang-pdf" | "pdf-thanh-anh"
        | "trich-anh-tu-pdf" | "pdf-sang-van-ban" | "pdf-sang-html" | "dem-tu-pdf" => {
            render::run_render(slug, input, opts)
        }

        _ => Err(ToolError::new(
            ErrorCode::NotFound,
            format!("pdf handler không có `{slug}`"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use serde_json::json;
    use std::io::{Cursor, Write as _};

    fn exec(slug: &str, input: Value) -> ToolOutput {
        run(slug, &input, &ExecuteOptions::default()).expect(slug)
    }

    #[test]
    fn vietnamese_unicode_stamps_edit_create_roundtrip() {
        let base = exec(
            "van-ban-sang-pdf",
            json!({"text": "Xin chào Việt Nam: ă â đ ê ô ơ ư ế ệ ử ữ!"}),
        );
        let b64_pdf = STANDARD.encode(&base.artifacts[0].bytes);

        // Verify font check sees embedded TrueType font on inline /Resources!
        let fonts = exec("phong-chu-pdf", json!({"file_base64": b64_pdf}));
        let f_arr = fonts.result["fonts"].as_array().expect("fonts");
        assert!(!f_arr.is_empty(), "expected non-empty fonts");
        assert!(f_arr.iter().any(|f| f["embedded"] == true));

        // Stamp Vietnamese watermark + header/footer + extract back cleanly!
        let wm = exec(
            "chen-watermark-pdf",
            json!({"file_base64": b64_pdf, "text": "BẢN NHÁP ĐẶC BIỆT", "opacity": 0.3, "angle": 45}),
        );
        let hf = exec(
            "dau-trang-chan-trang-pdf",
            json!({"file_base64": STANDARD.encode(&wm.artifacts[0].bytes), "header_left": "Tài liệu · {n}/{total}", "footer_right": "Mật"}),
        );
        let txt = exec(
            "pdf-sang-van-ban",
            json!({"file_base64": STANDARD.encode(&hf.artifacts[0].bytes)}),
        );
        let ext = txt.result["text"].as_str().unwrap_or("");
        assert!(ext.contains("Xin chào Việt Nam"), "ext: {ext}");
        assert!(ext.contains("BẢN NHÁP ĐẶC BIỆT"), "ext: {ext}");
        assert!(ext.contains("Tài liệu · 1/1"), "ext: {ext}");
    }

    #[test]
    fn aes256_encrypt_with_object_gaps_and_permissions() {
        // Build PDF with an unreferenced gap object so pre-encrypt prune/renumber is exercised!
        let mut doc = Document::with_version("1.4");
        let _unused = doc.add_object(dictionary! { "Unused" => 123 });
        let pages_id = doc.new_object_id();
        let f_id = doc.add_object(
            dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" },
        );
        let cs_id = doc.add_object(lopdf::Stream::new(
            dictionary! {},
            b"BT /F1 14 Tf 40 700 Td (HELLO-AES256) Tj ET".to_vec(),
        ));
        let pid = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => f_id } },
            "Contents" => cs_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(
                dictionary! { "Type" => "Pages", "Kids" => vec![pid.into()], "Count" => 1 },
            ),
        );
        let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", cat);
        let raw = save_raw(&mut doc).unwrap();
        let raw_b64 = STANDARD.encode(&raw);

        // Encrypt with AES-256 (V5/R6).
        let enc = exec(
            "dat-mat-khau-pdf",
            json!({"file_base64": raw_b64, "password": "secret"}),
        );
        assert!(enc.result["algorithm"]
            .as_str()
            .unwrap()
            .contains("AES-256"));
        let enc_b64 = STANDARD.encode(&enc.artifacts[0].bytes);

        // Extract text with password succeeds; wrong password fails!
        let dec_txt = exec(
            "pdf-sang-van-ban",
            json!({"file_base64": enc_b64, "password": "secret"}),
        );
        assert!(dec_txt.result["text"]
            .as_str()
            .unwrap()
            .contains("HELLO-AES256"));
        assert!(run(
            "pdf-sang-van-ban",
            &json!({"file_base64": enc_b64, "password": "wrong"}),
            &ExecuteOptions::default()
        )
        .is_err());

        // Verify PDFium itself opens our AES-256 V5/R6 file!
        if let Ok(p) = render::pdfium() {
            assert!(p
                .load_pdf_from_byte_slice(&enc.artifacts[0].bytes, Some("secret"))
                .is_ok());
        }

        // gioi-han-quyen-pdf sets empty user password so readers/go-mat-khau-pdf open immediately.
        let rest = exec(
            "gioi-han-quyen-pdf",
            json!({"file_base64": raw_b64, "allow_print": false, "allow_copy": false}),
        );
        assert_eq!(rest.result["open_without_password"], true);
        let rest_b64 = STANDARD.encode(&rest.artifacts[0].bytes);
        let unlocked = exec("go-mat-khau-pdf", json!({"file_base64": rest_b64}));
        assert_eq!(unlocked.result["decrypted"], true);
    }

    #[test]
    fn image_extract_flate_smask_indexed_and_compress() {
        // Create RGBA PNG -> anh-sang-pdf -> trich-anh-tu-pdf -> nen-pdf
        let mut rgba = ::image::RgbaImage::new(64, 64);
        for (x, y, px) in rgba.enumerate_pixels_mut() {
            *px = ::image::Rgba([
                (x * 4) as u8,
                (y * 4) as u8,
                180,
                if x < 32 { 128 } else { 255 },
            ]);
        }
        let mut png_bytes = Vec::new();
        ::image::DynamicImage::ImageRgba8(rgba)
            .write_to(&mut Cursor::new(&mut png_bytes), ::image::ImageFormat::Png)
            .unwrap();
        let pdf = exec(
            "anh-sang-pdf",
            json!({"files": [{"file_base64": STANDARD.encode(&png_bytes)}]}),
        );
        let pdf_b64 = STANDARD.encode(&pdf.artifacts[0].bytes);
        let ext = exec("trich-anh-tu-pdf", json!({"file_base64": pdf_b64}));
        assert_eq!(ext.result["images"], 1);
        assert_eq!(ext.artifacts[0].mime, "image/png");
        let extracted_img = ::image::load_from_memory(&ext.artifacts[0].bytes)
            .unwrap()
            .to_rgba8();
        assert_eq!(extracted_img.width(), 64);
        assert!(extracted_img.get_pixel(8, 8).0[3] < 200);

        let comp = exec(
            "nen-pdf",
            json!({"file_base64": pdf_b64, "level": "strong", "max_dimension": 32}),
        );
        assert!(comp.result["after_bytes"].as_u64().unwrap() > 0);
    }

    #[test]
    fn vector_imposition_nup_booklet_resize_duplicate_rotate() {
        let mut docx_buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut docx_buf);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("word/document.xml", opts).unwrap();
            zw.write_all(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Tiêu đề</w:t></w:r></w:p><w:p><w:r><w:t>Đoạn một</w:t></w:r></w:p><w:p><w:r><w:t>Đoạn hai</w:t></w:r></w:p></w:body></w:document>"#.as_bytes()).unwrap();
            zw.finish().unwrap();
        }
        let docx_pdf = exec(
            "word-sang-pdf",
            json!({"file_base64": STANDARD.encode(docx_buf.into_inner())}),
        );
        let b64_doc = STANDARD.encode(&docx_pdf.artifacts[0].bytes);

        let dup = exec(
            "nhan-ban-trang-pdf",
            json!({"file_base64": b64_doc, "times": 4}),
        );
        assert_eq!(dup.result["pages"], 4);
        let dup_doc = Document::load_mem(&dup.artifacts[0].bytes).unwrap();
        let dup_ids: HashSet<ObjectId> = dup_doc.get_pages().values().copied().collect();
        assert_eq!(
            dup_ids.len(),
            4,
            "each duplicated page must have a distinct ObjectId"
        );

        let nup6 = exec(
            "ghep-nhieu-trang-1-to-pdf",
            json!({"file_base64": STANDARD.encode(&dup.artifacts[0].bytes), "n": 6}),
        );
        assert_eq!(nup6.result["vector"], true);
        assert_eq!(nup6.result["n"], 6);

        let book = exec(
            "in-booklet-pdf",
            json!({"file_base64": STANDARD.encode(&dup.artifacts[0].bytes)}),
        );
        assert_eq!(book.result["sheets"], 2);
        assert_eq!(book.result["vector"], true);

        let resized = exec(
            "doi-kho-giay-pdf",
            json!({"file_base64": b64_doc, "paper_size": "A5"}),
        );
        assert_eq!(resized.result["vector"], true);

        let rot1 = exec(
            "xoay-trang-pdf",
            json!({"file_base64": b64_doc, "degrees": -90}),
        );
        let rot2 = exec(
            "xoay-trang-pdf",
            json!({"file_base64": STANDARD.encode(&rot1.artifacts[0].bytes), "degrees": -90}),
        );
        let dim = exec(
            "kich-thuoc-trang-pdf",
            json!({"file_base64": STANDARD.encode(&rot2.artifacts[0].bytes)}),
        );
        assert_eq!(dim.result["pages"][0]["rotate"], 180);
    }

    #[test]
    fn flatten_ap_and_pii_box_redaction() {
        // Build a PDF with an /Annot containing an /AP /N Form XObject
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let ap_id = doc.add_object(lopdf::Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Form", "FormType" => 1,
                "BBox" => vec![0.into(), 0.into(), 100.into(), 30.into()],
            },
            b"0.9 0.9 0.2 rg 0 0 100 30 re f".to_vec(),
        ));
        let annot_id = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget",
            "Rect" => vec![50.into(), 700.into(), 150.into(), 730.into()],
            "AP" => dictionary! { "N" => ap_id },
        });
        let pid = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Annots" => vec![annot_id.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(
                dictionary! { "Type" => "Pages", "Kids" => vec![pid.into()], "Count" => 1 },
            ),
        );
        let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id, "AcroForm" => dictionary! { "Fields" => vec![annot_id.into()] } });
        doc.trailer.set("Root", cat);
        let flat_in = save(&mut doc).unwrap();
        let flat = exec(
            "lam-phang-pdf",
            json!({"file_base64": STANDARD.encode(&flat_in)}),
        );
        assert_eq!(flat.result["flattened_annotations"], 1);
        let flat_doc = Document::load_mem(&flat.artifacts[0].bytes).unwrap();
        let flat_pid = *flat_doc.get_pages().values().next().unwrap();
        assert!(flat_doc
            .get_dictionary(flat_pid)
            .unwrap()
            .get(b"Annots")
            .is_err());
        assert!(flat_doc.catalog().unwrap().get(b"AcroForm").is_err());

        // PII redaction test
        let pii_pdf = exec(
            "van-ban-sang-pdf",
            json!({"text": "Email: alice@example.com Phone: 0912345678 CCCD: 079099001234"}),
        );
        let red_pii = exec(
            "che-thong-tin-pdf",
            json!({
                "file_base64": STANDARD.encode(&pii_pdf.artifacts[0].bytes),
                "pii": ["email", "phone", "cccd"]
            }),
        );
        let after_pii = exec(
            "pdf-sang-van-ban",
            json!({"file_base64": STANDARD.encode(&red_pii.artifacts[0].bytes)}),
        );
        let after_s = after_pii.result["text"].as_str().unwrap();
        assert!(!after_s.contains("alice@example.com"));
        assert!(!after_s.contains("0912345678"));
        assert!(!after_s.contains("079099001234"));
    }
}
