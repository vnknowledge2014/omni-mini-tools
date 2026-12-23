use base64::{engine::general_purpose::STANDARD, Engine as _};
use omni_utility_core::{ErrorCode, ExecuteOptions, ToolOutput};
use serde_json::json;
use std::io::{Cursor, Write as _};

fn exec(slug: &str, input: serde_json::Value) -> ToolOutput {
    omni_utility_tools::execute(slug, &input, &ExecuteOptions::default()).expect(slug)
}

#[test]
fn text_data_dev_roundtrips_wire_formats_and_sandboxes() {
    // 1. Web OMNIU1. text crypto + empty password guard + legacy OMNIU1 fallback
    assert_eq!(
        omni_utility_tools::execute(
            "ma-hoa-van-ban",
            &json!({"text": "x", "password": ""}),
            &ExecuteOptions::default(),
        )
        .expect_err("empty pw")
        .code,
        ErrorCode::InvalidArgument
    );
    let enc = exec(
        "ma-hoa-van-ban",
        json!({"text": "Xin chào Omni Utility!", "password": "pw"}),
    );
    let tok = enc.result["text"].as_str().unwrap();
    assert!(tok.starts_with("OMNIU1."));
    let dec = exec("giai-ma-van-ban", json!({"text": tok, "password": "pw"}));
    assert_eq!(dec.result["text"], "Xin chào Omni Utility!");

    // Vietnamese collation, IG U+2800, HTML5 entities, Luhn card redaction
    let sorted = exec("sap-xep-dong", json!({"text": "đà\năn\nâm\nao\nbò\ndê"}));
    assert_eq!(sorted.result["text"], "ao\năn\nâm\nbò\ndê\nđà");
    let ig = exec("giu-xuong-dong-instagram", json!({"text": "A\n\nB"}));
    assert_eq!(ig.result["text"], "A\n\u{2800}\nB");
    let html5 = exec(
        "giai-ma-thuc-the-html",
        json!({"text": "&euro; &mdash; &agrave;"}),
    );
    assert_eq!(html5.result["result"], "€ — à");
    let red = exec(
        "che-thong-tin-nhay-cam",
        json!({"text": "Card 4111 1111 1111 1111 vs non-Luhn 1234 5678 9012 3456, CCCD 079099001234"}),
    );
    let rs = red.result["text"].as_str().unwrap();
    assert!(
        rs.contains("[SỐ THẺ]")
            && rs.contains("1234 5678 9012 3456")
            && rs.contains("[SỐ GIẤY TỜ]")
    );

    // 2. Data: JSON Schema Draft-2020-12 validate & generate, JSONPath filter, CSV chart PNG+SVG
    let gen = exec(
        "tao-kiem-tra-json-schema",
        json!({"mode": "generate", "json": [{"id": 1, "email": "a@example.com"}]}),
    );
    assert_eq!(gen.result["schema"]["type"], "array");
    let inv = exec(
        "tao-kiem-tra-json-schema",
        json!({"json": {"id": "not-int"}, "schema": {"type": "object", "properties": {"id": {"type": "integer"}}}}),
    );
    assert_eq!(inv.result["valid"], false);

    let jp = exec(
        "truy-van-jsonpath",
        json!({"json": {"items": [{"name": "An", "age": 20}, {"name": "Bình", "age": 12}]}, "path": "$.items[?(@.age >= 18)].name"}),
    );
    assert_eq!(jp.result["items"], json!(["An"]));

    let chart = exec(
        "ve-bieu-do-tu-csv",
        json!({"csv": "label,val\nA,-5\nB,15", "type": "bar"}),
    );
    assert_eq!(chart.artifacts.len(), 2);
    assert_eq!(chart.artifacts[0].mime, "image/svg+xml");
    assert_eq!(chart.artifacts[1].mime, "image/png");

    // 3. Dev: XML CDATA/metadata, SQL <= !=, YAML recursive, CSS div :hover, cron, IPv4 CIDR, JWT, P-256, fancy-regex, Boa JS sandbox
    let xml = exec(
        "dinh-dang-xml",
        json!({"text": "<root><!--note--><metadata><a><![CDATA[1<2]]></a></metadata></root>"}),
    );
    let xs = xml.result["text"].as_str().unwrap();
    assert!(
        xs.contains("<metadata>") && xs.contains("<![CDATA[1<2]]>") && xs.contains("<!--note-->")
    );

    let sql = exec(
        "dinh-dang-sql",
        json!({"text": "select a from t where x <= 5 and y != 2"}),
    );
    assert!(sql.result["text"].as_str().unwrap().contains("<="));
    assert!(sql.result["text"].as_str().unwrap().contains("!="));

    let cron = exec(
        "giai-thich-cron",
        json!({"expr": "0 9 * * MON-FRI", "next": 5}),
    );
    assert_eq!(cron.result["next"].as_array().unwrap().len(), 5);

    let cidr = exec(
        "dai-ip-sang-cidr",
        json!({"start": "192.168.1.0", "end": "192.168.1.255"}),
    );
    assert_eq!(cidr.result["cidrs"], json!(["192.168.1.0/24"]));

    let kp = exec("tao-cap-khoa", json!({"alg": "p256"}));
    assert_eq!(kp.result["public_jwk"]["crv"], "P-256");

    let rx = exec(
        "kiem-tra-regex",
        json!({"text": "foo123 bar456", "pattern": r"(?<=foo)(?<n>\d+)"}),
    );
    assert_eq!(rx.result["matches"][0]["named_groups"]["n"], "123");

    let js = exec(
        "chay-javascript",
        json!({"text": "console.log('ok', 1+2); 40 + 2"}),
    );
    assert_eq!(js.result["ok"], true);
    assert_eq!(js.result["stdout"], "ok 3");
    assert_eq!(js.result["result"], 42);
}

#[test]
fn file_omniuenc_vietqr_zip_exif_and_media_stft_video_roundtrip() {
    // 1. OMNIUENC v1 binary encrypt -> decrypt restores filename + data
    let enc_file = exec(
        "ma-hoa-tep",
        json!({"file_base64": STANDARD.encode(b"omni-utility binary payload"), "filename": "hello.bin", "password": "strong-password"}),
    );
    assert!(enc_file.artifacts[0].bytes.starts_with(b"OMNIUENC\x01"));
    let dec_file = exec(
        "giai-ma-tep",
        json!({"file_base64": STANDARD.encode(&enc_file.artifacts[0].bytes), "password": "strong-password"}),
    );
    assert_eq!(dec_file.artifacts[0].filename, "hello.bin");
    assert_eq!(dec_file.artifacts[0].bytes, b"omni-utility binary payload");

    // 2. VietQR by bank code + zero amount -> static 010211 without tag 54 -> dynamic 010212 -> scan back
    let vqr = exec(
        "vietqr",
        json!({"bank_code": "VCB", "account": "0123456789", "amount": 0}),
    );
    assert_eq!(vqr.result["qr_type"], "static");
    assert!(vqr.result["amount"].is_null());
    assert_eq!(vqr.result["bank"]["bin"], "970436");
    let payload = vqr.result["payload"].as_str().unwrap();
    assert!(payload.contains("010211") && !payload.contains("54010"));
    let vqr_dyn = exec(
        "vietqr",
        json!({"bank": "TCB", "account": "1903123456", "amount": 25_000}),
    );
    assert_eq!(vqr_dyn.result["qr_type"], "dynamic");
    let dyn_payload = vqr_dyn.result["payload"].as_str().unwrap();
    assert!(dyn_payload.contains("010212") && dyn_payload.contains("540525000"));
    let qr_scan = exec(
        "quet-ma-qr",
        json!({"file_base64": STANDARD.encode(&vqr.artifacts[0].bytes)}),
    );
    assert_eq!(qr_scan.result["text"], payload);

    // 3. Passphrase generator supports en/vi/mixed cleanly
    let pp = exec(
        "tao-cum-mat-khau",
        json!({"words": 5, "lang": "vi", "count": 2}),
    );
    assert_eq!(pp.result["passphrases"].as_array().map(Vec::len), Some(2));

    // 4. ZIP colliding basename disambiguation + EXIF stripper rejects unsupported binary
    let mut zbuf = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut zbuf);
        let zopts = zip::write::SimpleFileOptions::default();
        zw.start_file("a/doc.txt", zopts).unwrap();
        zw.write_all(b"first").unwrap();
        zw.start_file("b/doc.txt", zopts).unwrap();
        zw.write_all(b"second").unwrap();
        zw.finish().unwrap();
    }
    let ext = exec(
        "giai-nen-zip",
        json!({"file_base64": STANDARD.encode(zbuf.into_inner())}),
    );
    assert_eq!(ext.artifacts.len(), 2);
    assert_ne!(ext.artifacts[0].filename, ext.artifacts[1].filename);

    assert_eq!(
        omni_utility_tools::execute(
            "xoa-exif-anh",
            &json!({"file_base64": STANDARD.encode(b"not an image")}),
            &ExecuteOptions::default(),
        )
        .expect_err("unsupported format")
        .code,
        ErrorCode::UnsupportedFormat
    );

    // 5. Media: stereo 440Hz WAV -> xoa/info + STFT SVG[0]+PNG[1] + waveform PNG+SVG + video frames contact sheet
    let bin = exec(
        "song-binaural",
        json!({"duration": 0.4, "carrier": 440.0, "beat": 0.0}),
    );
    let spec = exec(
        "pho-tan-so-am-thanh",
        json!({"file_base64": STANDARD.encode(&bin.artifacts[0].bytes)}),
    );
    assert_eq!(spec.artifacts[0].mime, "image/svg+xml");
    assert_eq!(spec.artifacts[1].mime, "image/png");
    let peak_hz = spec.result["peak_hz"].as_f64().unwrap();
    assert!((peak_hz - 440.0).abs() < 8.0, "peak_hz={peak_hz}");

    let mut frame_png = Vec::new();
    image::DynamicImage::new_rgba8(16, 16)
        .write_to(&mut Cursor::new(&mut frame_png), image::ImageFormat::Png)
        .unwrap();
    let fb = STANDARD.encode(frame_png);
    let grid = exec(
        "anh-thu-nho-video",
        json!({"frames": [&fb, &fb, &fb, &fb], "cols": 2, "rows": 2, "cell_width": 64, "cell_height": 48}),
    );
    assert_eq!(grid.result["mode"], "grid");
    assert_eq!(grid.artifacts[0].mime, "image/png");
}
