use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::{ImageFormat, Rgba, RgbaImage};
use lopdf::{content::Content, content::Operation, dictionary, Document, Object, Stream};
use omni_utility_core::{ErrorCode, ExecuteOptions};
use serde_json::json;
use std::io::{Cursor, Write as _};

fn run_ok(slug: &str, input: serde_json::Value) -> omni_utility_core::ToolOutput {
    omni_utility_tools::execute(slug, &input, &ExecuteOptions::default()).expect(slug)
}

fn run_err(
    slug: &str,
    input: serde_json::Value,
    opts: &ExecuteOptions,
) -> omni_utility_core::ToolError {
    omni_utility_tools::execute(slug, &input, opts).expect_err(slug)
}

fn tiny_png_rgba(r: u8, g: u8, b: u8, a: u8, w: u32, h: u32) -> Vec<u8> {
    let img = RgbaImage::from_pixel(w, h, Rgba([r, g, b, a]));
    let mut buf = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
        .expect("png");
    buf
}

fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in entries {
            w.start_file(*name, opts).expect("start_file");
            w.write_all(data).expect("write");
        }
        w.finish().expect("finish");
    }
    buf.into_inner()
}

fn sample_wav_mono(samples: &[i16], rate: u32) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    {
        let mut w = hound::WavWriter::new(&mut buf, spec).expect("wav");
        for &s in samples {
            w.write_sample(s).expect("sample");
        }
        w.finalize().expect("finalize");
    }
    buf.into_inner()
}

#[test]
fn dispatch_metadata_and_byte_limits() {
    assert_eq!(omni_utility_tools::MODULE_NAMES.len(), 10);
    let total_slugs: usize = omni_utility_tools::MODULE_NAMES
        .iter()
        .map(|m| omni_utility_tools::slugs_for_module(m).len())
        .sum();
    assert_eq!(total_slugs, 522);
    assert_eq!(
        omni_utility_tools::module_for_slug("word-counter"),
        Some("text")
    );
    assert_eq!(
        omni_utility_tools::module_for_slug("http-request"),
        Some("dev")
    );
    assert!(omni_utility_tools::is_network_slug("http-request"));
    assert!(!omni_utility_tools::is_network_slug("word-counter"));
    assert!(omni_utility_tools::is_nondeterministic_slug(
        "uuid-generator"
    ));
    assert!(omni_utility_tools::is_nondeterministic_slug(
        "passphrase-generator"
    ));
    assert!(omni_utility_tools::is_nondeterministic_slug(
        "random-number-generator"
    ));
    assert!(omni_utility_tools::is_nondeterministic_slug(
        "current-unix-timestamp"
    ));
    assert!(!omni_utility_tools::is_nondeterministic_slug(
        "word-counter"
    ));
    assert!(!omni_utility_tools::is_nondeterministic_slug(
        "loan-interest-calculator"
    ));

    let tiny_json_limit = ExecuteOptions {
        max_output_bytes: 12,
        ..ExecuteOptions::default()
    };
    let err = run_err(
        "word-counter",
        json!({"text": "xin chào thế giới"}),
        &tiny_json_limit,
    );
    assert_eq!(err.code, ErrorCode::TooLarge);

    let tiny_artifact_limit = ExecuteOptions {
        max_total_artifact_bytes: 64,
        ..ExecuteOptions::default()
    };
    let err = run_err(
        "qr-generator",
        json!({"text": "https://example.com", "size": 256}),
        &tiny_artifact_limit,
    );
    assert_eq!(err.code, ErrorCode::TooLarge);
}

#[test]
fn sec_c1_allow_fs_gating_and_pre_read_size_cap() {
    let denied_opts = ExecuteOptions::default();
    assert!(!denied_opts.allow_fs);

    let fs_probes = [
        ("pdf-to-text", json!({"path": "/etc/passwd"})),
        ("image-to-base64", json!({"path": "/etc/passwd"})),
        ("list-zip-contents", json!({"file": "/etc/passwd"})),
        (
            "compare-files",
            json!({"left_path": "/etc/passwd", "right": STANDARD.encode(b"a")}),
        ),
        (
            "compare-images",
            json!({"left_path": "/etc/passwd", "right": STANDARD.encode(tiny_png_rgba(255, 0, 0, 255, 2, 2))}),
        ),
        ("merge-images", json!({"files": [{"path": "/etc/passwd"}]})),
        ("audio-spectrogram", json!({"path": "/etc/passwd"})),
        ("webcam-capture", json!({"path": "/etc/passwd"})),
    ];
    for (slug, payload) in fs_probes {
        let err = run_err(slug, payload, &denied_opts);
        assert_eq!(
            err.code,
            ErrorCode::NetworkDenied,
            "{slug} leaked or did not return NetworkDenied when allow_fs=false: {err:?}"
        );
    }

    let tmp_path = std::env::temp_dir().join(format!(
        "omni-utility-sec-c1-{}-{}.txt",
        std::process::id(),
        filetime_tag()
    ));
    std::fs::write(&tmp_path, b"hello omni-utility allow_fs test payload").expect("write tmp");

    let local_ok = ExecuteOptions::local_cli();
    let res = omni_utility_tools::execute(
        "image-to-base64",
        &json!({"path": tmp_path.to_string_lossy()}),
        &local_ok,
    )
    .expect("allow_fs=true");
    assert_eq!(
        res.result["base64"],
        STANDARD.encode(b"hello omni-utility allow_fs test payload")
    );

    let local_tiny = ExecuteOptions {
        max_output_bytes: 8,
        ..ExecuteOptions::local_cli()
    };
    let err = run_err(
        "image-to-base64",
        json!({"path": tmp_path.to_string_lossy()}),
        &local_tiny,
    );
    let _ = std::fs::remove_file(&tmp_path);
    assert_eq!(err.code, ErrorCode::TooLarge);
}

fn filetime_tag() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}

#[test]
fn sec_c2_ssrf_blocks_private_and_ignores_allow_private_and_dev_fixes() {
    let opts = ExecuteOptions::default();
    for url in [
        "http://127.0.0.1:8080/secret",
        "http://localhost/admin",
        "http://[::1]:37712/metrics",
        "http://169.254.169.254/latest/meta-data/",
        "http://10.0.0.1/",
    ] {
        let err = run_err(
            "http-request",
            json!({"url": url, "allow_private": true}),
            &opts,
        );
        assert_eq!(
            err.code,
            ErrorCode::NetworkDenied,
            "expected NetworkDenied for {url} even with allow_private=true, got {err:?}"
        );
    }

    let html_comment = run_ok("format-html", json!({"text": "<!-- hi --><p>ok</p>"}));
    assert_eq!(
        html_comment.result["text"].as_str().unwrap_or(""),
        "<p>ok</p>\n"
    );
    let unclosed_comment = run_ok("format-html", json!({"text": "<p>a</p><!-- unclosed"}));
    assert_eq!(
        unclosed_comment.result["text"].as_str().unwrap_or(""),
        "<p>a</p>\n"
    );

    assert_eq!(
        run_err(
            "totp-generator",
            json!({"secret": "JBSWY3DPEHPK3PXP", "period": 0}),
            &opts
        )
        .code,
        ErrorCode::InvalidArgument
    );
    assert_eq!(
        run_err(
            "totp-generator",
            json!({"secret": "JBSWY3DPEHPK3PXP", "digits": 20}),
            &opts
        )
        .code,
        ErrorCode::InvalidArgument
    );

    let v4_zero = run_ok("ipv4-subnet-calculator", json!({"cidr": "192.168.1.1/0"}));
    assert_eq!(v4_zero.result["netmask"], "0.0.0.0");
    let v6_64 = run_ok("ipv6-calculator", json!({"cidr": "2001:db8::1/64"}));
    assert_eq!(v6_64.result["netmask"], "ffff:ffff:ffff:ffff::");
    let v6_zero = run_ok("ipv6-calculator", json!({"cidr": "2001:db8::1/0"}));
    assert_eq!(v6_zero.result["netmask"], "::");

    let chmod = run_ok("chmod-calculator", json!({"mode": "755"}));
    assert_eq!(chmod.result["symbolic"], "rwxr-xr-x");
    let chmod_suid = run_ok("chmod-calculator", json!({"mode": "4755"}));
    assert_eq!(chmod_suid.result["symbolic"], "rwsr-xr-x");

    let js = run_ok(
        "javascript-runner",
        json!({"text": "if (a < b && c > d) { return '</script>'; }"}),
    );
    let js_html = String::from_utf8_lossy(&js.artifacts[0].bytes);
    assert!(js_html.contains("if (a < b && c > d)"));
    assert!(js_html.contains("<\\/script>"));

    let jwt = run_ok(
        "jwt-generator",
        json!({"payload": {"sub": "u1"}, "secret": "s3cr3t", "alg": "HS256"}),
    );
    let token = jwt.result["token"].as_str().expect("token");
    let dec = run_ok("jwt-decode", json!({"token": token, "secret": "s3cr3t"}));
    assert_eq!(dec.result["signature_valid"], true);

    let none_jwt = format!(
        "{}.{}.",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"alg":"NoNe","typ":"JWT"}"#),
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"sub":"admin"}"#),
    );
    let dec_none = run_ok("jwt-decode", json!({"token": none_jwt, "secret": "s3cr3t"}));
    assert_eq!(dec_none.result["signature_valid"], false);
    let audit_none = run_ok("jwt-security-checker", json!({"token": none_jwt}));
    assert!(audit_none.result["issues"]
        .as_array()
        .is_some_and(|a| !a.is_empty()));

    let rsa_min = run_ok("rsa-key-generator", json!({"bits": 512}));
    assert_eq!(rsa_min.result["bits"], 1024);

    let b36 = run_ok(
        "number-base-converter",
        json!({"value": "-255", "from": 10}),
    );
    assert_eq!(b36.result["decimal"], -255);

    let sql_ins = run_ok(
        "sql-insert-generator",
        json!({"table": "my\"tbl", "rows": [{"a": 1}]}),
    );
    assert!(sql_ins.result["sql"]
        .as_str()
        .unwrap_or("")
        .contains("\"my\"\"tbl\""));

    let fixed_clock = ExecuteOptions {
        now: Some("2023-11-14T22:13:20Z".to_owned()),
        ..ExecuteOptions::default()
    };
    let ts = omni_utility_tools::execute("current-unix-timestamp", &json!({}), &fixed_clock)
        .expect("ts");
    assert_eq!(ts.result["unix"], 1_700_000_000);

    assert_eq!(
        run_err("browser-info", json!({}), &opts).code,
        ErrorCode::UnsupportedFormat
    );
    let ua = run_ok(
        "browser-info",
        json!({"user_agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X) Chrome/120.0.0.0"}),
    );
    assert_eq!(ua.result["browser"], "Chrome");
    assert_eq!(ua.result["os"], "macOS");

    assert_eq!(
        run_err("keyboard-tester", json!({}), &opts).code,
        ErrorCode::UnsupportedFormat
    );
    let kb = run_ok("keyboard-tester", json!({"key": "Enter", "ctrl": true}));
    assert_eq!(kb.result["category"], "control");
    assert_eq!(kb.result["ctrl"], true);
}

#[test]
fn crypto_envelope_rejects_malformed_segments() {
    let enc = run_ok(
        "encrypt-text",
        json!({"text": "secret note", "password": "pw"}),
    );
    let payload = enc.result["text"].as_str().expect("payload").to_owned();
    let dec = run_ok("decrypt-text", json!({"text": payload, "password": "pw"}));
    assert_eq!(dec.result["text"], "secret note");

    let tampered_extra = format!("{payload}.extra");
    assert_eq!(
        run_err(
            "decrypt-text",
            json!({"text": tampered_extra, "password": "pw"}),
            &ExecuteOptions::default()
        )
        .code,
        ErrorCode::DecodeError
    );

    let short_salt = format!(
        "omni:v1.{}.AAAAAAAAAAAAAAAA.AAAA",
        STANDARD.encode(b"short")
    );
    assert_eq!(
        run_err(
            "decrypt-text",
            json!({"text": short_salt, "password": "pw"}),
            &ExecuteOptions::default()
        )
        .code,
        ErrorCode::DecodeError
    );
}

#[test]
fn sec_c4_pdf_redaction_and_pdf_fixes() {
    let created = run_ok(
        "text-to-pdf",
        json!({"text": "Line 1 public\nSECRET-TOKEN-123\nLine 3 footer"}),
    );
    let pdf_bytes = created.artifacts[0].bytes.clone();
    let pdf_b64 = STANDARD.encode(&pdf_bytes);

    // SEC-C4: genuine content-stream redaction removes text completely
    let redacted = run_ok(
        "redact-pdf",
        json!({"file_base64": pdf_b64, "redact": "SECRET-TOKEN-123"}),
    );
    assert!(redacted.result["redactions"].as_u64().unwrap_or(0) >= 1);
    let red_b64 = STANDARD.encode(&redacted.artifacts[0].bytes);
    let extracted = run_ok("pdf-to-text", json!({"file_base64": red_b64}));
    let ext_text = extracted.result["text"].as_str().unwrap_or("");
    assert!(
        !ext_text.contains("SECRET-TOKEN-123"),
        "redacted token remained in extracted text: {ext_text}"
    );
    assert!(ext_text.contains("Line 1 public"));

    // Encrypted PDF cannot be redacted without password
    let enc = run_ok(
        "protect-pdf",
        json!({"file_base64": pdf_b64, "password": "pass"}),
    );
    let enc_b64 = STANDARD.encode(&enc.artifacts[0].bytes);
    assert_eq!(
        run_err(
            "redact-pdf",
            json!({"file_base64": enc_b64, "redact": "Line"}),
            &ExecuteOptions::default()
        )
        .code,
        ErrorCode::UnsupportedFormat
    );

    // Form XObject (Do) without target match or when unreadable rejects unsafe redaction
    let mut xobj_doc = Document::with_version("1.5");
    let pages_id = xobj_doc.new_object_id();
    let xobj_stream = Stream::new(
        dictionary! { "Type" => "XObject", "Subtype" => "Form" },
        b"BT (SECRET-XOBJ) Tj ET".to_vec(),
    );
    let xobj_id = xobj_doc.add_object(xobj_stream);
    let page_stream = Stream::new(dictionary! {}, b"q /Fm1 Do Q".to_vec());
    let content_id = xobj_doc.add_object(page_stream);
    let page_id = xobj_doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        "Resources" => dictionary! { "XObject" => dictionary! { "Fm1" => xobj_id } },
        "Contents" => content_id,
    });
    xobj_doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let cat_id = xobj_doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    xobj_doc.trailer.set("Root", cat_id);
    let mut xobj_bytes = Vec::new();
    xobj_doc.save_to(&mut xobj_bytes).expect("save xobj pdf");
    let xobj_err = run_err(
        "redact-pdf",
        json!({"file_base64": STANDARD.encode(&xobj_bytes), "redact": "SECRET-XOBJ"}),
        &ExecuteOptions::default(),
    );
    assert_eq!(xobj_err.code, ErrorCode::UnsupportedFormat);

    // Merge 2 PDFs (verifying per-file ID remapping)
    let p2 = run_ok("text-to-pdf", json!({"text": "Second PDF"}));
    let merged = run_ok(
        "merge-pdf",
        json!({"files": [
            {"file_base64": pdf_b64},
            {"file_base64": STANDARD.encode(&p2.artifacts[0].bytes)}
        ]}),
    );
    assert_eq!(merged.result["pages"], 2);
    let merged_count = run_ok(
        "count-pdf-pages",
        json!({"file_base64": STANDARD.encode(&merged.artifacts[0].bytes)}),
    );
    assert_eq!(merged_count.result["pages"], 2);

    // Change PDF password (old_password -> new_password)
    let rekeyed = run_ok(
        "change-pdf-password",
        json!({"file_base64": enc_b64, "old_password": "pass", "new_password": "newpass"}),
    );
    let rk_b64 = STANDARD.encode(&rekeyed.artifacts[0].bytes);
    assert!(omni_utility_tools::execute(
        "pdf-to-text",
        &json!({"file_base64": rk_b64, "password": "newpass"}),
        &ExecuteOptions::default(),
    )
    .is_ok());
    assert!(omni_utility_tools::execute(
        "pdf-to-text",
        &json!({"file_base64": rk_b64, "password": "pass"}),
        &ExecuteOptions::default(),
    )
    .is_err());

    // Margins & inspection tools
    let margined = run_ok(
        "add-pdf-margins",
        json!({"file_base64": pdf_b64, "margin": 36.0}),
    );
    let info = run_ok(
        "pdf-toolkit",
        json!({"file_base64": STANDARD.encode(&margined.artifacts[0].bytes)}),
    );
    assert_eq!(info.result["pages"], 1);
    let w = info.result["page_sizes"][0]["width"]
        .as_f64()
        .unwrap_or(0.0);
    assert!(w > 600.0, "expected widened MediaBox width, got {w}");

    // pdf-color-inspector inspects color space rather than fonts
    let mut color_doc = Document::load_mem(&pdf_bytes).expect("load");
    let pid = *color_doc.get_pages().values().next().expect("page");
    let color_ops = Content {
        operations: vec![
            Operation::new("rg", vec![1.0.into(), 0.0.into(), 0.0.into()]),
            Operation::new("re", vec![10.into(), 10.into(), 50.into(), 50.into()]),
            Operation::new("f", vec![]),
        ],
    }
    .encode()
    .expect("encode");
    color_doc
        .add_page_contents(pid, color_ops)
        .expect("add content");
    let mut color_bytes = Vec::new();
    color_doc.save_to(&mut color_bytes).expect("save");
    let colors = run_ok(
        "pdf-color-inspector",
        json!({"file_base64": STANDARD.encode(&color_bytes)}),
    );
    assert!(colors.result["color_spaces"]
        .as_array()
        .is_some_and(|a| a.iter().any(|v| v == "DeviceRGB")));

    // pdf-presenter reports real page count & slides
    let slides = run_ok("pdf-presenter", json!({"file_base64": pdf_b64}));
    assert_eq!(slides.result["pages"], 1);
    assert_eq!(slides.result["slides"].as_array().map(Vec::len), Some(1));

    // interleave-pdf-pages interleaves multi-page PDFs safely
    let inter = run_ok(
        "interleave-pdf-pages",
        json!({"files": [
            {"file_base64": pdf_b64},
            {"file_base64": STANDARD.encode(&p2.artifacts[0].bytes)}
        ]}),
    );
    assert_eq!(inter.result["pages"], 2);

    // pdf-to-webp encodes real WebP (RIFF....WEBP) when pdfium is loadable on this host
    match omni_utility_tools::execute(
        "pdf-to-webp",
        &json!({"file_base64": pdf_b64}),
        &ExecuteOptions::default(),
    ) {
        Ok(webp_out) => {
            assert_eq!(webp_out.artifacts[0].mime, "image/webp");
            assert!(webp_out.artifacts[0].filename.ends_with(".webp"));
            assert!(webp_out.artifacts[0].bytes.starts_with(b"RIFF"));
        }
        Err(e) if e.code == ErrorCode::UnsupportedCodec => {
            // Host lacks compatible native libpdfium (e.g. x86_64 dylib on ARM64 macOS)
        }
        Err(e) => panic!("unexpected pdf-to-webp error: {e:?}"),
    }

    // Markdown -> PDF heading & multi-page pagination
    let long_md = (1..=120)
        .map(|i| format!("- Item line number {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let md_pdf = run_ok(
        "markdown-to-pdf",
        json!({"text": format!("# Heading\n{long_md}")}),
    );
    assert!(md_pdf.result["pages"].as_u64().unwrap_or(0) >= 2);

    // Bounded page range (<= 10_000)
    assert_eq!(
        run_err(
            "split-pdf",
            json!({"file_base64": pdf_b64, "pages": "1-999999"}),
            &ExecuteOptions::default()
        )
        .code,
        ErrorCode::LimitExceeded
    );

    // Stream ending in `ET` without trailing newline must not glue onto `q` (`ETq`)
    let mut et_doc = Document::with_version("1.4");
    let et_pages = et_doc.new_object_id();
    let et_font = et_doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let et_stream = Stream::new(
        dictionary! {},
        b"BT /F1 24 Tf 72 720 Td (Hello PDF) Tj ET".to_vec(),
    );
    let et_cid = et_doc.add_object(et_stream);
    let et_pid = et_doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => et_pages,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        "Resources" => dictionary! { "Font" => dictionary! { "F1" => et_font } },
        "Contents" => et_cid,
    });
    et_doc.objects.insert(
        et_pages,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![et_pid.into()],
            "Count" => 1,
        }),
    );
    let et_cat = et_doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => et_pages });
    et_doc.trailer.set("Root", et_cat);
    let mut et_bytes = Vec::new();
    et_doc.save_to(&mut et_bytes).expect("save et_doc");
    let et_b64 = STANDARD.encode(&et_bytes);

    let et_redacted = run_ok(
        "redact-pdf",
        json!({"file_base64": et_b64, "text": "NoMatch", "x": 0, "y": 0, "width": 64, "height": 48}),
    );
    let et_out_doc = Document::load_mem(&et_redacted.artifacts[0].bytes).expect("load et redacted");
    let et_out_pid = *et_out_doc.get_pages().values().next().expect("page");
    let et_ops = et_out_doc
        .get_and_decode_page_content(et_out_pid)
        .expect("decode et redacted");
    assert!(
        !et_ops.operations.iter().any(|op| op.operator == "ETq"),
        "ETq token gluing regression: {:?}",
        et_ops.operations
    );
    assert!(et_ops.operations.iter().any(|op| op.operator == "q"));
    assert!(et_ops.operations.iter().any(|op| op.operator == "Q"));

    let stamped = run_ok(
        "pdf-date-stamp",
        json!({"file_base64": et_b64, "date": "2026-12-15"}),
    );
    let stamped_doc = Document::load_mem(&stamped.artifacts[0].bytes).expect("load stamped");
    let stamped_pid = *stamped_doc.get_pages().values().next().expect("page");
    let stamped_ops = stamped_doc
        .get_and_decode_page_content(stamped_pid)
        .expect("decode stamped");
    assert!(!stamped_ops.operations.iter().any(|op| op.operator == "ETq"));
    let stamped_text = run_ok(
        "pdf-to-text",
        json!({"file_base64": STANDARD.encode(&stamped.artifacts[0].bytes)}),
    );
    let st = stamped_text.result["text"].as_str().unwrap_or("");
    assert!(st.contains("Hello PDF"));
    assert!(st.contains("2026-12-15"));
}

#[test]
fn sec_h3_file_qr_zip_vietqr_and_passphrase_fixes() {
    // Non-colliding QR artifacts + in-memory QR decoding
    let qr = run_ok(
        "qr-generator",
        json!({"text": "omni-utility-qr-in-memory", "size": 256, "filename": "badge"}),
    );
    assert_eq!(qr.artifacts.len(), 2);
    assert_eq!(qr.artifacts[0].filename, "badge.png");
    assert_eq!(qr.artifacts[1].filename, "badge.svg");

    let decoded = run_ok(
        "qr-barcode-scanner",
        json!({"file_base64": STANDARD.encode(&qr.artifacts[0].bytes)}),
    );
    assert_eq!(decoded.result["text"], "omni-utility-qr-in-memory");

    // ZIP path traversal (backslash & drive letters) fails closed
    let evil_zip = make_zip(&[("..\\..\\evil.txt", b"bad"), ("safe/ok.txt", b"good")]);
    assert_eq!(
        run_err(
            "extract-zip",
            json!({"file_base64": STANDARD.encode(&evil_zip)}),
            &ExecuteOptions::default()
        )
        .code,
        ErrorCode::DecodeError
    );
    let drive_zip = make_zip(&[("C:drive.txt", b"bad2")]);
    assert_eq!(
        run_err(
            "extract-zip",
            json!({"file_base64": STANDARD.encode(&drive_zip)}),
            &ExecuteOptions::default()
        )
        .code,
        ErrorCode::DecodeError
    );
    let safe_zip = make_zip(&[("safe/ok.txt", b"good")]);
    let ext = run_ok(
        "extract-zip",
        json!({"file_base64": STANDARD.encode(&safe_zip)}),
    );
    assert_eq!(ext.result["count"], 1);
    assert_eq!(ext.artifacts.len(), 1);
    assert_eq!(ext.artifacts[0].bytes, b"good");

    // Zip bomb bounded before allocating huge payload
    let bomb_zip = make_zip(&[("big.bin", &vec![b'A'; 4096])]);
    let tiny_zip_opts = ExecuteOptions {
        max_total_artifact_bytes: 512,
        ..ExecuteOptions::default()
    };
    let bomb_err = run_err(
        "extract-zip",
        json!({"file_base64": STANDARD.encode(&bomb_zip)}),
        &tiny_zip_opts,
    );
    assert_eq!(bomb_err.code, ErrorCode::TooLarge);

    // VietQR EMVCo Tag 38 TLV + amount + ASCII folding
    let vqr_dyn = run_ok(
        "vietqr",
        json!({
            "bank_bin": "970436",
            "account": "0123456789",
            "amount": 50000,
            "merchant": "Cửa hàng Phở",
            "city": "Hà Nội"
        }),
    );
    let payload = vqr_dyn.result["payload"].as_str().expect("payload");
    assert!(
        payload.contains("010212"),
        "dynamic POI expected: {payload}"
    );
    assert!(payload.contains("A000000727"));
    assert!(payload.contains("QRIBFTTA"));
    assert!(payload.contains("540550000"));
    assert!(payload.is_ascii(), "EMVCo payload must be ASCII: {payload}");

    let vqr_stat = run_ok(
        "vietqr",
        json!({"bank_bin": "970436", "account": "0123456789"}),
    );
    assert!(vqr_stat.result["payload"]
        .as_str()
        .unwrap_or("")
        .contains("010211"));

    // Passphrase uses >=1024 words & OS RNG
    let pp1 = run_ok("passphrase-generator", json!({"words": 6}));
    let pp2 = run_ok("passphrase-generator", json!({"words": 6}));
    assert_ne!(pp1.result["passphrase"], pp2.result["passphrase"]);

    // Exif strip MIME + batch compare/rename
    let png = tiny_png_rgba(10, 20, 30, 255, 4, 4);
    let stripped = run_ok(
        "remove-image-exif",
        json!({"file_base64": STANDARD.encode(&png)}),
    );
    assert_eq!(stripped.artifacts[0].mime, "image/png");
    assert!(stripped.artifacts[0].filename.ends_with(".png"));

    assert_eq!(
        run_err(
            "compare-files",
            json!({"left": STANDARD.encode(b"abc")}),
            &ExecuteOptions::default()
        )
        .code,
        ErrorCode::InvalidArgument
    );
    let renamed = run_ok(
        "batch-rename-files",
        json!({"names": ["a.txt", "b.txt"], "pattern": "{index}_{name}.{ext}"}),
    );
    assert_eq!(renamed.result["mapping"][0]["to"], "1_a.txt");
    assert_eq!(renamed.result["mapping"][0]["index"], 1);
    assert_eq!(renamed.result["mapping"][1]["to"], "2_b.txt");
    assert_eq!(renamed.result["mapping"][1]["index"], 2);
}

#[test]
fn image_media_calc_data_text_design_business_fixes() {
    let png = tiny_png_rgba(255, 0, 0, 255, 8, 8);
    let png_b64 = STANDARD.encode(&png);

    // Image fixes
    let ig_story = run_ok("instagram-story-image", json!({"text": "Hello"}));
    assert_eq!(ig_story.result["width"], 1080);
    assert_eq!(ig_story.result["height"], 1920);

    let yt = run_ok("youtube-thumbnail", json!({"text": "Title"}));
    assert_eq!(yt.result["width"], 1280);
    assert_eq!(yt.result["height"], 720);

    let cb = run_ok("colorblindness-simulator", json!({"file_base64": png_b64}));
    assert_eq!(cb.result["op"], "colorblind");

    let sheet = run_ok(
        "contact-sheet-generator",
        json!({"files": [{"file_base64": png_b64}, {"file_base64": png_b64}], "columns": 2, "cell": 16}),
    );
    assert_eq!(sheet.result["cells"], 2);

    let cropped = run_ok(
        "batch-crop-images",
        json!({"files": [{"file_base64": png_b64}], "x": 1, "y": 1, "width": 4, "height": 3}),
    );
    let cropped_img = image::load_from_memory(&cropped.artifacts[0].bytes).expect("img");
    assert_eq!(cropped_img.width(), 4);
    assert_eq!(cropped_img.height(), 3);

    let picked = run_ok(
        "image-color-picker",
        json!({"file_base64": png_b64, "x": 2, "y": 2}),
    );
    assert_eq!(picked.result["hex"], "#ff0000");

    let svg_xss = run_ok(
        "svg-pattern-generator",
        json!({"color": "#000\" onload=\"alert(1)"}),
    );
    let svg_s = String::from_utf8_lossy(&svg_xss.artifacts[0].bytes);
    assert!(!svg_s.contains("onload=\"alert(1)\""));

    // Media fixes: binaural stereo & short spectrum
    let bin = run_ok("binaural-beats", json!({"duration": 0.1}));
    let reader = hound::WavReader::new(Cursor::new(&bin.artifacts[0].bytes)).expect("wav");
    assert_eq!(reader.spec().channels, 2);

    let short_wav = sample_wav_mono(&[1000], 8000);
    let spec = run_ok(
        "audio-spectrogram",
        json!({"file_base64": STANDARD.encode(&short_wav)}),
    );
    assert!(spec.artifacts[0].mime == "image/svg+xml");

    // Calc fixes: safe evaluator, vn_words, Miller-Rabin, O(1) weekdays, gross/net
    let expr = run_ok(
        "scientific-calculator",
        json!({"expression": "2 + 3 * 4^2 - sqrt(16)"}),
    );
    assert_eq!(expr.result["value"], 46.0);

    let words_1005 = run_ok("amount-to-words", json!({"amount": 1005}));
    assert_eq!(
        words_1005.result["text"],
        "một nghìn không trăm linh năm đồng"
    );
    let words_neg = run_ok("number-to-words", json!({"amount": -123}));
    assert_eq!(words_neg.result["text"], "âm một trăm hai mươi ba");
    let words_min = run_ok("number-to-words", json!({"amount": i64::MIN}));
    assert!(words_min.result["text"]
        .as_str()
        .unwrap_or("")
        .starts_with("âm "));

    let prime = run_ok("prime-checker", json!({"n": 2_305_843_009_213_693_951i64}));
    assert_eq!(prime.result["is_prime"], true);

    let wd = run_ok(
        "workday-counter",
        json!({"start": "1900-01-01", "end": "2100-01-01"}),
    );
    assert!(wd.result["weekdays"].as_i64().unwrap_or(0) > 50_000);

    let gn = run_ok("gross-net-salary-calculator", json!({"gross": 30_000_000}));
    let target_net = gn.result["net"].as_f64().expect("net");
    let ng = run_ok(
        "gross-net-salary-calculator",
        json!({"net": target_net, "mode": "net-to-gross"}),
    );
    assert!((ng.result["gross"].as_f64().unwrap_or(0.0) - 30_000_000.0).abs() < 2.0);

    // Data fixes: sparse huge key doesn't OOM, CSV wider row doesn't panic, dup removed count accurate
    let unflat = run_ok(
        "unflatten-json",
        json!({"json": r#"{"9999999999":"safe"}"#}),
    );
    assert_eq!(unflat.result["json"]["9999999999"], "safe");

    let csv_sql = run_ok(
        "csv-to-sql",
        json!({"csv": "a,b\n1,2,extra_col", "table": "my`tbl"}),
    );
    assert!(csv_sql.result["sql"]
        .as_str()
        .unwrap_or("")
        .contains("`my``tbl`"));

    let dedup = run_ok("deduplicate-csv-rows", json!({"csv": "a\n1\n2\n1\n"}));
    assert_eq!(dedup.result["removed"], 1);

    let schema_check = run_ok(
        "json-schema-validator",
        json!({
            "json": r#"{"age": -1}"#,
            "schema": {"type": "object", "required": ["name", "age"], "properties": {"age": {"type": "integer", "minimum": 0}}}
        }),
    );
    assert_eq!(schema_check.result["valid"], false);

    // Text fixes: unstyle, single-pass html decode, morse digits, base64 url_safe, case-converter mode
    let bold = run_ok("bold-unicode-text", json!({"text": "Xin chào 123"}));
    let unst = run_ok(
        "plain-text-normalizer",
        json!({"text": bold.result["text"]}),
    );
    assert_eq!(unst.result["text"], "Xin chào 123");

    let dbl = run_ok(
        "html-entity-decode",
        json!({"text": "&amp;lt;script&amp;gt;"}),
    );
    assert_eq!(dbl.result["result"], "&lt;script&gt;");

    let morse = run_ok("morse-code", json!({"text": "sos 42!"}));
    let morse_back = run_ok(
        "morse-code",
        json!({"text": morse.result["result"], "decode": true}),
    );
    assert_eq!(morse_back.result["result"], "sos 42!");

    let b64_url = run_ok("base64-encode", json!({"text": "a+b/c=", "url_safe": true}));
    let b64_s = b64_url.result["result"].as_str().unwrap_or("");
    assert!(!b64_s.contains('+') && !b64_s.contains('/') && !b64_s.contains('='));

    let camel = run_ok(
        "case-converter",
        json!({"text": "xin chào", "mode": "camel"}),
    );
    assert_eq!(camel.result["text"], "xinChao");

    // Design fixes
    assert_eq!(
        run_err(
            "color-picker",
            json!({"color": "#zzzzzz"}),
            &ExecuteOptions::default()
        )
        .code,
        ErrorCode::InvalidArgument
    );
    let rgba_col = run_ok("color-picker", json!({"color": "rgba(255, 0, 128, 0.5)"}));
    assert_eq!(rgba_col.result["rgb"], json!([255, 0, 128]));

    let shadow = run_ok("css-box-shadow-generator", json!({"color": "#11223380"}));
    let shadow_css = shadow.result["css"].as_str().unwrap_or("");
    assert!(
        !shadow_css.contains("8066"),
        "double alpha produced: {shadow_css}"
    );

    let opt_svg = run_ok(
        "optimize-svg",
        json!({"svg": "<!-- license --><svg><rect width=\"1\" height=\"1\"/></svg>"}),
    );
    assert!(opt_svg.result["text"]
        .as_str()
        .unwrap_or("")
        .starts_with("<svg>"));

    let paired = run_ok("font-pairing", json!({"family": "Playfair Display Serif"}));
    assert!(paired.result["pairings"]
        .as_array()
        .is_some_and(|a| !a.is_empty()));

    let fluid = run_ok("fluid-typography-calculator", json!({}));
    assert!(fluid.result["css"][0]
        .as_str()
        .unwrap_or("")
        .contains("clamp("));

    // Json-sang-sql heterogeneous keys, all-null col -> TEXT, escaped table
    let jsql = run_ok(
        "json-to-sql",
        json!({
            "json": r#"[{"a": 1, "n": null}, {"a": 2, "b": "hi", "n": null}]"#,
            "table": "tbl\"x"
        }),
    );
    let jsql_s = jsql.result["sql"].as_str().expect("sql");
    assert!(jsql_s.contains("\"tbl\"\"x\""));
    assert!(jsql_s.contains("\"b\" TEXT"));
    assert!(jsql_s.contains("\"n\" TEXT"));

    // Chart CSV with negative numbers emits non-negative rect width
    let chart = run_ok(
        "csv-chart-generator",
        json!({"csv": "label,val\nLoss,-25\nGain,100"}),
    );
    let chart_svg = String::from_utf8_lossy(&chart.artifacts[0].bytes);
    assert!(!chart_svg.contains("width=\"-"));

    // Deterministic clock across business + calc
    let fixed_clock = ExecuteOptions {
        now: Some("2023-11-14T22:13:20Z".to_owned()),
        ..ExecuteOptions::default()
    };
    let age = omni_utility_tools::execute(
        "age-calculator",
        &json!({"birth": "2000-11-14"}),
        &fixed_clock,
    )
    .expect("age");
    assert_eq!(age.result["age"], 23);

    let inv = omni_utility_tools::execute(
        "sales-invoice-generator",
        &json!({
            "number": "<script>1</script>",
            "currency": "USD",
            "items": [{"name": "Audit", "qty": 2, "price": 50.0, "unit": "h"}],
            "notes": "Paid"
        }),
        &fixed_clock,
    )
    .expect("invoice");
    let inv_html = String::from_utf8_lossy(&inv.artifacts[1].bytes);
    assert!(!inv_html.contains("<script>1</script>"));
    assert!(inv_html.contains("$50.00"));
    assert!(inv_html.contains("2023-11-14"));
}

#[test]
fn pro_qr_enforces_sec_c1_allow_fs_on_logo_path() {
    let denied = omni_utility_tools::execute(
        "pro-qr-generator",
        &json!({
            "text": "https://infiniteagentlabs.com",
            "logo_path": "/etc/hosts"
        }),
        &ExecuteOptions::default(),
    )
    .expect_err("logo_path must be denied when allow_fs=false");
    assert_eq!(denied.code, ErrorCode::NetworkDenied);

    let icon_ok = omni_utility_tools::execute(
        "pro-qr-generator",
        &json!({
            "text": "https://infiniteagentlabs.com",
            "logo_icon": "link",
            "size": 512,
            "formats": ["png"]
        }),
        &ExecuteOptions::default(),
    )
    .expect("logo_icon must work with allow_fs=false");
    assert_eq!(icon_ok.result["ec_level"], "H");
}
