use base64::{engine::general_purpose::STANDARD, Engine as _};
use omni_utility_core::ExecuteOptions;
use serde_json::json;

fn run(slug: &str, input: serde_json::Value) -> omni_utility_core::ToolOutput {
    omni_utility_tools::execute(slug, &input, &ExecuteOptions::default()).expect(slug)
}

#[test]
fn text_contracts() {
    let out = run("dem-tu", json!({"text": "xin chào thế giới"}));
    assert_eq!(out.result["words"], 4);
    assert_eq!(out.result["characters"], 17);

    let out = run("chuyen-chu-hoa", json!({"text": "Xin chào"}));
    assert_eq!(out.result["text"], "XIN CHÀO");

    let out = run("kieu-snake-case", json!({"text": "Xin chào thế giới"}));
    assert_eq!(out.result["text"], "xin_chao_the_gioi");

    let out = run("tao-slug-url", json!({"text": "Xin chào thế giới!"}));
    assert_eq!(out.result["text"], "xin-chao-the-gioi");
}

#[test]
fn codec_contracts() {
    let encoded = run("ma-hoa-base64", json!({"text": "xin chào"}));
    let text = encoded.result["result"].as_str().expect("base64");
    assert_eq!(text, "eGluIGNow6Bv");
    let decoded = run("giai-ma-base64", json!({"text": text}));
    assert_eq!(decoded.result["result"], "xin chào");

    let out = run(
        "tao-ma-bam-hash",
        json!({"text": "hello", "algo": "sha256"}),
    );
    assert_eq!(
        out.result["hex"],
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );

    let out = run(
        "tao-ma-totp",
        json!({"secret": "JBSWY3DPEHPK3PXP", "time": 1700000000}),
    );
    assert_eq!(out.result["code"], "324550");
}

#[test]
fn data_contracts() {
    let out = run("csv-sang-json", json!({"csv": "a,b\n1,2\n3,4"}));
    assert_eq!(out.result["json"][0]["a"], 1);
    assert_eq!(out.result["json"][1]["b"], 4);

    let out = run(
        "dinh-dang-json",
        json!({"json": "{\"b\":1,\"a\":2}", "sort_keys": true}),
    );
    let text = out.result["text"].as_str().expect("json");
    assert!(text.find("\"a\"").unwrap_or(usize::MAX) < text.find("\"b\"").unwrap_or(usize::MAX));

    let out = run("tinh-thong-ke-mo-ta", json!({"numbers": "1 2 3 4 5"}));
    assert_eq!(out.result["mean"], 3.0);
    assert_eq!(out.result["median"], 3.0);
}

#[test]
fn calc_contracts() {
    let out = run(
        "tinh-lai-vay",
        json!({"principal": 100000000, "rate": 8, "months": 24}),
    );
    let pay = out.result["monthly_payment"].as_f64().expect("payment");
    assert!((pay - 4_522_729.15).abs() < 0.1);

    let out = run(
        "doi-don-vi-chieu-dai",
        json!({"value": 1, "from": "m", "to": "cm"}),
    );
    assert_eq!(out.result["value"], 100.0);

    let out = run("doc-so-tien-bang-chu", json!({"amount": 123456789}));
    assert!(out.result["words"]
        .as_str()
        .unwrap_or("")
        .contains("một trăm hai mươi ba triệu"));
}

#[test]
fn design_contract() {
    let out = run(
        "kiem-tra-tuong-phan",
        json!({"foreground": "#000000", "background": "#ffffff"}),
    );
    assert_eq!(out.result["ratio"], 21.0);
    assert_eq!(out.result["aaa"], true);
}

#[test]
fn artifact_contracts() {
    let out = run("ma-qr", json!({"text": "https://example.com", "size": 256}));
    assert_eq!(out.artifacts.len(), 2);
    let png = out
        .artifacts
        .iter()
        .find(|a| a.mime == "image/png")
        .expect("png");
    assert!(png.bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    let svg = out
        .artifacts
        .iter()
        .find(|a| a.mime == "image/svg+xml")
        .expect("svg");
    assert!(String::from_utf8_lossy(&svg.bytes).contains("<svg"));

    let zip = run(
        "tao-tep-zip",
        json!({"files": [{"name": "a.txt", "file_base64": STANDARD.encode(b"hello")}]}),
    );
    let bytes = &zip.artifacts[0].bytes;
    let listing = run(
        "xem-noi-dung-zip",
        json!({"file_base64": STANDARD.encode(bytes)}),
    );
    assert_eq!(listing.result["count"], 1);
    assert_eq!(listing.result["items"][0]["name"], "a.txt");
}

#[test]
fn pdf_contracts() {
    let created = run("van-ban-sang-pdf", json!({"text": "Xin chào\nĐây là PDF."}));
    let pdf = created
        .artifacts
        .iter()
        .find(|a| a.mime == "application/pdf")
        .expect("pdf");
    assert!(pdf.bytes.starts_with(b"%PDF"));
    let b64 = STANDARD.encode(&pdf.bytes);

    let count = run("dem-trang-pdf", json!({"file_base64": b64}));
    assert_eq!(count.result["pages"], 1);

    let protected = run(
        "dat-mat-khau-pdf",
        json!({"file_base64": b64, "password": "1234"}),
    );
    let enc = STANDARD.encode(&protected.artifacts[0].bytes);
    let text = run(
        "pdf-sang-van-ban",
        json!({"file_base64": enc, "password": "1234"}),
    );
    assert!(text.result["text"]
        .as_str()
        .unwrap_or("")
        .contains("Xin chào"));

    let wrong = omni_utility_tools::execute(
        "pdf-sang-van-ban",
        &json!({"file_base64": enc, "password": "bad"}),
        &ExecuteOptions::default(),
    );
    assert!(wrong.is_err());
}

#[test]
fn pro_qr_contract() {
    let out = run(
        "tao-ma-qr-chuyen-nghiep",
        json!({
            "url": "https://infiniteagentlabs.com",
            "preset": "adobe-modern",
            "dot_style": "fluid",
            "marker_border": "leaf",
            "marker_center": "circle",
            "gradient_type": "linear",
            "gradient_colors": ["#2563EB", "#7C3AED"],
            "logo_icon": "star",
            "frame": "bottom-banner",
            "frame_text": "QUÉT MÃ NGAY",
            "size": 512,
            "formats": ["all"]
        }),
    );
    assert_eq!(out.artifacts.len(), 6);
    assert_eq!(out.result["ec_level"], "H");
    assert_eq!(out.result["quality"]["verified_scannable"], true);
    assert_eq!(out.result["quality"]["decoded_matches_payload"], true);
    let by_ext = |ext: &str| {
        out.artifacts
            .iter()
            .find(|a| a.filename.ends_with(ext))
            .expect(ext)
    };
    assert!(String::from_utf8_lossy(&by_ext(".svg").bytes).contains("<svg"));
    assert!(by_ext(".png").bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    assert!(by_ext(".jpg").bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
    assert!(by_ext(".webp").bytes.starts_with(b"RIFF"));
    assert!(by_ext(".pdf").bytes.starts_with(b"%PDF-"));
    assert!(String::from_utf8_lossy(&by_ext(".eps").bytes).starts_with("%!PS-Adobe-3.0 EPSF-3.0"));
}
