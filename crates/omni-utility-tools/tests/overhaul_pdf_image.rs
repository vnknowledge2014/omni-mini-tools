use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::{GenericImageView, ImageFormat, Rgba, RgbaImage};
use lopdf::Document;
use omni_utility_core::{ErrorCode, ExecuteOptions, ToolOutput};
use serde_json::json;
use std::io::{Cursor, Write as _};

fn exec(slug: &str, input: serde_json::Value) -> ToolOutput {
    omni_utility_tools::execute(slug, &input, &ExecuteOptions::default()).expect(slug)
}

fn png_b64(img: &RgbaImage) -> String {
    let mut buf = Vec::new();
    image::DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
        .expect("png");
    STANDARD.encode(buf)
}

#[test]
fn pdf_truetype_unicode_encryption_imposition_smask_and_converters() {
    // 1. Vietnamese TrueType creation -> watermark -> header/footer -> font check -> extract
    let created = exec(
        "van-ban-sang-pdf",
        json!({"text": "Xin chào Việt Nam: ă â đ ê ô ơ ư ế ệ ử ữ!"}),
    );
    let pdf1_b64 = STANDARD.encode(&created.artifacts[0].bytes);
    let fonts = exec("phong-chu-pdf", json!({"file_base64": pdf1_b64}));
    assert!(fonts.result["fonts"]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|f| f["embedded"] == true)));

    let wm = exec(
        "chen-watermark-pdf",
        json!({"file_base64": pdf1_b64, "text": "BẢN MẪU", "opacity": 0.25}),
    );
    let hf = exec(
        "dau-trang-chan-trang-pdf",
        json!({"file_base64": STANDARD.encode(&wm.artifacts[0].bytes), "header_left": "Omni Utility · {n}/{total}"}),
    );
    let txt = exec(
        "pdf-sang-van-ban",
        json!({"file_base64": STANDARD.encode(&hf.artifacts[0].bytes)}),
    );
    let ext = txt.result["text"].as_str().unwrap_or("");
    assert!(ext.contains("Xin chào Việt Nam"));
    assert!(ext.contains("BẢN MẪU"));
    assert!(ext.contains("Omni Utility · 1/1"));

    // 2. AES-256 (V5/R6) encrypt -> rekey -> empty-user-pw permissions -> unlock
    let enc = exec(
        "dat-mat-khau-pdf",
        json!({"file_base64": pdf1_b64, "password": "secret"}),
    );
    assert!(enc.result["algorithm"]
        .as_str()
        .unwrap_or("")
        .contains("AES-256"));
    let enc_b64 = STANDARD.encode(&enc.artifacts[0].bytes);
    let rekey = exec(
        "doi-mat-khau-pdf",
        json!({"file_base64": enc_b64, "old_password": "secret", "new_password": "secret2"}),
    );
    let unlocked = exec(
        "go-mat-khau-pdf",
        json!({"file_base64": STANDARD.encode(&rekey.artifacts[0].bytes), "password": "secret2"}),
    );
    assert_eq!(unlocked.result["decrypted"], true);

    let perms = exec(
        "gioi-han-quyen-pdf",
        json!({"file_base64": pdf1_b64, "allow_print": false, "allow_copy": false}),
    );
    assert_eq!(perms.result["open_without_password"], true);
    let perms_unlock = exec(
        "go-mat-khau-pdf",
        json!({"file_base64": STANDARD.encode(&perms.artifacts[0].bytes)}),
    );
    assert_eq!(perms_unlock.result["decrypted"], true);

    // 3. OOXML DOCX + PPTX + HTML -> vector imposition (N-up, booklet, resize, rotate, duplicate)
    let mut docx_buf = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut docx_buf);
        let zopts = zip::write::SimpleFileOptions::default();
        zw.start_file("word/document.xml", zopts).unwrap();
        zw.write_all(
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Báo cáo Tiếng Việt</w:t></w:r></w:p></w:body></w:document>"#
                .as_bytes(),
        )
        .unwrap();
        zw.finish().unwrap();
    }
    let docx_pdf = exec(
        "word-sang-pdf",
        json!({"file_base64": STANDARD.encode(docx_buf.into_inner())}),
    );
    let doc_b64 = STANDARD.encode(&docx_pdf.artifacts[0].bytes);
    let dup = exec(
        "nhan-ban-trang-pdf",
        json!({"file_base64": doc_b64, "times": 4}),
    );
    assert_eq!(dup.result["pages"], 4);
    let dup_doc = Document::load_mem(&dup.artifacts[0].bytes).unwrap();
    let unique_ids: std::collections::HashSet<_> = dup_doc.get_pages().values().copied().collect();
    assert_eq!(unique_ids.len(), 4);

    let nup = exec(
        "ghep-nhieu-trang-1-to-pdf",
        json!({"file_base64": STANDARD.encode(&dup.artifacts[0].bytes), "n": 6}),
    );
    assert_eq!(nup.result["vector"], true);

    let booklet = exec(
        "in-booklet-pdf",
        json!({"file_base64": STANDARD.encode(&dup.artifacts[0].bytes)}),
    );
    assert_eq!(booklet.result["sheets"], 2);
    assert_eq!(booklet.result["vector"], true);

    let a5 = exec(
        "doi-kho-giay-pdf",
        json!({"file_base64": doc_b64, "paper_size": "A5"}),
    );
    assert_eq!(a5.result["vector"], true);

    let rot = exec(
        "xoay-trang-pdf",
        json!({"file_base64": doc_b64, "degrees": -90}),
    );
    let rot_info = exec(
        "kich-thuoc-trang-pdf",
        json!({"file_base64": STANDARD.encode(&rot.artifacts[0].bytes)}),
    );
    assert_eq!(rot_info.result["pages"][0]["rotate"], 270);

    // 4. RGBA -> anh-sang-pdf -> trich-anh-tu-pdf (/SMask alpha) -> nen-pdf -> PII redaction
    let mut rgba = RgbaImage::new(48, 48);
    for (x, y, px) in rgba.enumerate_pixels_mut() {
        *px = Rgba([
            (x * 5) as u8,
            (y * 5) as u8,
            180,
            if x < 24 { 90 } else { 255 },
        ]);
    }
    let img_pdf = exec(
        "anh-sang-pdf",
        json!({"files": [{"file_base64": png_b64(&rgba)}]}),
    );
    let img_pdf_b64 = STANDARD.encode(&img_pdf.artifacts[0].bytes);
    let extracted_imgs = exec("trich-anh-tu-pdf", json!({"file_base64": img_pdf_b64}));
    assert_eq!(extracted_imgs.result["images"], 1);
    let ex_img = image::load_from_memory(&extracted_imgs.artifacts[0].bytes)
        .unwrap()
        .to_rgba8();
    assert!(ex_img.get_pixel(8, 8)[3] < 160);

    let comp = exec(
        "nen-pdf",
        json!({"file_base64": img_pdf_b64, "level": "strong", "max_dimension": 24}),
    );
    assert!(comp.result["after_bytes"].as_u64().unwrap_or(0) > 0);

    let pii_pdf = exec(
        "van-ban-sang-pdf",
        json!({"text": "Email: alice@example.com CCCD: 079099001234 Phone: 0912345678"}),
    );
    let red = exec(
        "che-thong-tin-pdf",
        json!({
            "file_base64": STANDARD.encode(&pii_pdf.artifacts[0].bytes),
            "pii": ["email", "cccd", "phone"]
        }),
    );
    let red_txt = exec(
        "pdf-sang-van-ban",
        json!({"file_base64": STANDARD.encode(&red.artifacts[0].bytes)}),
    );
    let rs = red_txt.result["text"].as_str().unwrap_or("");
    assert!(
        !rs.contains("alice@example.com")
            && !rs.contains("079099001234")
            && !rs.contains("0912345678")
    );

    // HTML & Markdown -> PDF
    let hpdf = exec(
        "html-sang-pdf",
        json!({"html": "<h1>Xin chào</h1><p>Đoạn 1</p>"}),
    );
    assert!(hpdf.artifacts[0].bytes.starts_with(b"%PDF"));
}

#[test]
fn image_avif_lossy_webp_svg_bg_cvd_mockups_sprite_and_icons() {
    // 1. AVIF roundtrip decode (avif-sang-png & avif-sang-jpg)
    let sample = RgbaImage::from_pixel(20, 20, Rgba([20, 140, 100, 255]));
    let mut avif_bytes = Vec::new();
    image::DynamicImage::ImageRgba8(sample.clone())
        .write_to(&mut Cursor::new(&mut avif_bytes), ImageFormat::Avif)
        .expect("encode avif");
    let avif_b64 = STANDARD.encode(&avif_bytes);
    let avif_png = exec("avif-sang-png", json!({"file_base64": avif_b64}));
    assert_eq!(avif_png.artifacts[0].mime, "image/png");
    assert_eq!(
        image::load_from_memory(&avif_png.artifacts[0].bytes)
            .unwrap()
            .dimensions(),
        (20, 20)
    );
    let avif_jpg = exec("avif-sang-jpg", json!({"file_base64": avif_b64}));
    assert_eq!(avif_jpg.artifacts[0].mime, "image/jpeg");

    // 2. Lossy WebP size comparison + RGBA->JPEG white alpha compositing
    let mut textured = RgbaImage::new(96, 96);
    for (x, y, px) in textured.enumerate_pixels_mut() {
        let h = (x.wrapping_mul(2654435761) ^ y.wrapping_mul(2246822519)) >> 24;
        *px = Rgba([
            ((x * 3 + h) % 255) as u8,
            ((y * 5 + (h >> 2)) % 255) as u8,
            (((x + y) * 2) % 255) as u8,
            255,
        ]);
    }
    let tex_b64 = png_b64(&textured);
    let webp_50 = exec(
        "jpg-sang-webp",
        json!({"file_base64": tex_b64, "quality": 45}),
    );
    let webp_100 = exec(
        "jpg-sang-webp",
        json!({"file_base64": tex_b64, "quality": 100}),
    );
    assert_eq!(&webp_50.artifacts[0].bytes[12..16], b"VP8 ");
    assert_eq!(&webp_100.artifacts[0].bytes[12..16], b"VP8L");
    assert!(webp_50.artifacts[0].bytes.len() < webp_100.artifacts[0].bytes.len());

    let clear = RgbaImage::from_pixel(16, 16, Rgba([0, 0, 0, 0]));
    let jpg_clear = exec("png-sang-jpg", json!({"file_base64": png_b64(&clear)}));
    let dec_clear = image::load_from_memory(&jpg_clear.artifacts[0].bytes).unwrap();
    assert!(dec_clear.get_pixel(8, 8)[0] > 245);

    // 3. SVG -> PNG renders Vietnamese text via shared fontdb
    let svg_res = exec(
        "svg-sang-png",
        json!({"svg": r##"<svg xmlns="http://www.w3.org/2000/svg" width="220" height="72"><rect width="220" height="72" fill="#ffffff"/><text x="16" y="46" font-size="24" fill="#111111">Xin chào Omni Utility</text></svg>"##}),
    );
    let dec_svg = image::load_from_memory(&svg_res.artifacts[0].bytes)
        .unwrap()
        .to_rgba8();
    assert!(
        dec_svg
            .pixels()
            .filter(|p| p[0] < 80 && p[1] < 80 && p[2] < 80)
            .count()
            > 40
    );

    // 4. Border flood-fill preserves white interior + signature transparent trim
    let mut ring = RgbaImage::from_pixel(32, 32, Rgba([255, 255, 255, 255]));
    for y in 6..26 {
        for x in 6..26 {
            if !(9..23).contains(&x) || !(9..23).contains(&y) {
                ring.put_pixel(x, y, Rgba([12, 12, 12, 255]));
            }
        }
    }
    let ring_b64 = png_b64(&ring);
    let nobg = exec("xoa-nen-anh", json!({"file_base64": ring_b64}));
    let nobg_img = image::load_from_memory(&nobg.artifacts[0].bytes)
        .unwrap()
        .to_rgba8();
    assert_eq!(nobg_img.get_pixel(0, 0)[3], 0);
    assert_eq!(nobg_img.get_pixel(16, 16)[3], 255);

    let sig = exec(
        "tach-chu-ky",
        json!({"file_base64": ring_b64, "padding": 2}),
    );
    let sig_img = image::load_from_memory(&sig.artifacts[0].bytes)
        .unwrap()
        .to_rgba8();
    assert!(sig_img.width() < 32 && sig_img.get_pixel(0, 0)[3] == 0);

    // 5. CVD + filters + sprite sheet + ICO + code snapshot + mockup + hardware gate
    let cvd = exec(
        "mo-phong-mu-mau",
        json!({"palette": ["#ef4444", "#22c55e", "#0f172a"]}),
    );
    assert_eq!(cvd.result["op"], "colorblind");
    assert!(cvd.result["palette_analysis"]["conflicts"]
        .as_array()
        .is_some_and(|a| !a.is_empty()));

    let noir = exec(
        "bo-loc-anh",
        json!({"file_base64": tex_b64, "preset": "noir"}),
    );
    let vintage = exec(
        "bo-loc-anh",
        json!({"file_base64": tex_b64, "preset": "vintage"}),
    );
    assert_eq!(noir.result["op"], "noir");
    assert_ne!(noir.artifacts[0].bytes, vintage.artifacts[0].bytes);

    let sprite = exec(
        "tao-sprite-sheet",
        json!({"files": [
            {"name": "a.png", "file_base64": png_b64(&sample)},
            {"name": "b.png", "file_base64": png_b64(&sample)}
        ]}),
    );
    assert_eq!(sprite.artifacts.len(), 3);
    assert_eq!(sprite.artifacts[1].mime, "text/css");
    assert_eq!(sprite.artifacts[2].mime, "application/json");

    let ico = exec(
        "anh-sang-ico",
        json!({"file_base64": png_b64(&sample), "sizes": [16, 32, 48]}),
    );
    assert_eq!(
        u16::from_le_bytes([ico.artifacts[0].bytes[4], ico.artifacts[0].bytes[5]]),
        3
    );

    let snap = exec(
        "chup-anh-ma-nguon",
        json!({"code": "fn main() {\n    println!(\"Xin chào\");\n}", "language": "rust"}),
    );
    assert_eq!(snap.artifacts[0].mime, "image/png");

    let mac = exec(
        "khung-cua-so-macos",
        json!({"file_base64": png_b64(&sample), "title": "Omni Utility"}),
    );
    assert_eq!(mac.artifacts[0].mime, "image/png");

    let cam_err =
        omni_utility_tools::execute("chup-anh-webcam", &json!({}), &ExecuteOptions::default())
            .expect_err("webcam needs buffer");
    assert_eq!(cam_err.code, ErrorCode::UnsupportedFormat);
}
