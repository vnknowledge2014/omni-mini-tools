use base64::{engine::general_purpose::STANDARD, Engine as _};
use omni_utility_core::{ExecuteOptions, ToolOutput};
use omni_utility_tools::common::NOTO_SANS_TTF;
use serde_json::json;

fn exec(slug: &str, input: serde_json::Value) -> ToolOutput {
    omni_utility_tools::execute(slug, &input, &ExecuteOptions::default()).expect(slug)
}

#[test]
fn calc_2026_pit_evn_loans_bigint_stats_time_and_units() {
    // 1. 2026 default VN PIT + 2025 mode + Net-to-Gross roundtrip
    let s26 = exec("tinh-luong-gross-net", json!({"gross": 30_000_000}));
    assert_eq!(s26.result["regime"], "2026");
    assert_eq!(s26.result["deductions"]["personal"], 15_500_000.0);
    let net26 = s26.result["net"].as_f64().unwrap();
    let back26 = exec(
        "tinh-luong-gross-net",
        json!({"net": net26, "mode": "net-to-gross"}),
    );
    assert!((back26.result["gross"].as_f64().unwrap() - 30_000_000.0).abs() < 2.0);

    let s25 = exec(
        "tinh-luong-gross-net",
        json!({"gross": 30_000_000, "regime": "2025"}),
    );
    assert_eq!(s25.result["regime"], "2025");
    assert_eq!(s25.result["deductions"]["personal"], 11_000_000.0);

    // 2. EVN 6-tier (10/05/2025) kWh + appliance estimation
    let evn = exec("tinh-tien-dien", json!({"kwh": 100}));
    assert_eq!(evn.result["cost_before_vat"], 201_700.0);
    assert_eq!(evn.result["cost_with_vat_8"], 217_836.0);
    let evn_dev = exec(
        "tinh-tien-dien",
        json!({"devices": [{"name": "AC", "watts": 1000, "qty": 1, "hours_per_day": 5, "days": 20}], "vat": true}),
    );
    assert_eq!(evn_dev.result["kwh"], 100.0);
    assert_eq!(evn_dev.result["cost"], 217_836.0);

    // 3. Home mortgage schedule, freelance rate, zero-default-tip bill splitter
    let mort = exec(
        "tinh-vay-mua-nha",
        json!({"price": 3_000_000_000_i64, "down_percent": 30, "rate": 9, "years": 20, "method": "declining"}),
    );
    assert_eq!(mort.result["loan_amount"], 2_100_000_000.0);
    assert_eq!(mort.result["yearly_schedule"].as_array().unwrap().len(), 20);

    let fl = exec(
        "tinh-gia-freelance",
        json!({"monthly_income": 40_000_000, "monthly_expenses": 0, "billable_hours_per_week": 20, "billable_weeks": 50, "tax_percent": 0, "buffer_percent": 0}),
    );
    assert_eq!(fl.result["hourly_rate"], 480_000.0);

    let bill = exec("chia-tien-hoa-don", json!({"bill": 200_000, "people": 2}));
    assert_eq!(bill.result["tip"], 0.0);
    assert_eq!(bill.result["per_person"], 100_000.0);

    // 4. BigInt words, 5000!, Euclidean mod, complex quadratic, sci eval, VN stats, Tet lunar, VN units
    let big_w = exec(
        "doc-so-thanh-chu",
        json!({"amount": "1234567890123456789012345"}),
    );
    assert_eq!(big_w.result["digits"], 25);

    let f5000 = exec("tinh-giai-thua", json!({"n": 5000}));
    assert_eq!(f5000.result["digits"], 16326);

    let euc = exec(
        "phep-chia-lay-du",
        json!({"a": -7, "b": 3, "mode": "euclidean"}),
    );
    assert_eq!(euc.result["remainder"], 2);

    let quad = exec("giai-phuong-trinh-bac-hai", json!({"a": 1, "b": 0, "c": 1}));
    assert_eq!(quad.result["kind"], "nghiem-phuc");

    let sci = exec(
        "may-tinh-khoa-hoc",
        json!({"expression": "2(3+4)^2 + 5! - sin(30)", "angle": "deg"}),
    );
    assert_eq!(sci.result["value"], 98.0 + 120.0 - 0.5);

    let stats = exec("tinh-trung-binh-cong", json!({"numbers": "7,5 8,5"}));
    assert_eq!(stats.result["mean"], 8.0);

    let tet = omni_utility_tools::execute(
        "dem-nguoc-su-kien",
        &json!({"event": "tet"}),
        &ExecuteOptions {
            now: Some("2025-01-01T00:00:00Z".to_owned()),
            ..ExecuteOptions::default()
        },
    )
    .expect("tet");
    assert_eq!(tet.result["target_date"], "2025-01-29");

    let sao = exec(
        "doi-don-vi",
        json!({"group": "area", "value": 1, "from": "sào", "to": "m2"}),
    );
    assert_eq!(sao.result["value"], 360.0);
}

#[test]
fn design_and_business_uncollapsed_schemas_fonts_and_multipage_pdfs() {
    // Design: named CSS, palette un-double-encoded, SVG AST/security, 134 VN glyphs, CSS minifier
    let col = exec("chon-mau", json!({"color": "rebeccapurple"}));
    assert_eq!(col.result["hex"], "#663399");

    let pal = exec(
        "tao-bang-mau",
        json!({"color": "#0f766e", "scheme": "triadic"}),
    );
    assert!(pal.result["colors"].is_array());

    let svg_sec = exec(
        "phan-tich-svg",
        json!({"svg": r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0L8 8"/><script>alert(1)</script></svg>"##}),
    );
    assert_eq!(svg_sec.result["safe"], false);

    let blob = exec("tao-blob-svg", json!({"points": 8, "seed": 5}));
    assert!(blob.result["path"].as_str().unwrap_or("").contains(" C"));

    let font = exec(
        "kiem-tra-font",
        json!({"file_base64": STANDARD.encode(NOTO_SANS_TTF)}),
    );
    assert_eq!(font.result["vietnamese_total"], 134);
    assert_eq!(font.result["vietnamese_coverage_count"], 134);
    assert_eq!(font.result["vietnamese_supported"], true);

    let min_css = exec(
        "lam-dep-css",
        json!({"text": "/*! keep */ /* drop */ div :hover { color: red; }", "mode": "minify"}),
    );
    let min_s = min_css.result["text"].as_str().unwrap_or("");
    assert!(
        min_s.contains("/*! keep */") && !min_s.contains("drop") && min_s.contains("div :hover")
    );

    // Business: packing slip has no prices, expense report flips refund & signatures, PO labels, multipage vector PDF
    let pack = exec(
        "tao-phieu-dong-goi",
        json!({"items": [{"sku": "SKU-9", "name": "Hàng mẫu", "ordered_qty": 4, "shipped_qty": 4, "price": 999000}]}),
    );
    assert_eq!(pack.result["prices_omitted"], true);
    let pack_html = String::from_utf8_lossy(&pack.artifacts[1].bytes);
    assert!(!pack_html.contains("999.000"));
    let pack_pdf_txt = pdf_extract::extract_text_from_mem(&pack.artifacts[0].bytes).unwrap();
    assert!(!pack_pdf_txt.contains("999.000") && pack_pdf_txt.contains("SKU-9"));

    let exp = exec(
        "bao-cao-chi-phi",
        json!({"items": [{"date": "2026-01-10", "name": "Tàu", "price": 300_000}], "advance": 500_000}),
    );
    assert_eq!(exp.result["status"], "refund_company");
    assert_eq!(exp.result["refund_due"], 200_000.0);

    let po = exec("tao-don-dat-hang", json!({}));
    let po_html = String::from_utf8_lossy(&po.artifacts[1].bytes);
    assert!(po_html.contains("Buyer") && po_html.contains("Supplier"));

    let receipt = exec(
        "tao-bien-lai",
        json!({"circular": "200", "amount": 1_000_000}),
    );
    let rec_html = String::from_utf8_lossy(&receipt.artifacts[1].bytes);
    assert!(rec_html.contains("ĐÃ THANH TOÁN") && rec_html.contains("Thủ quỹ"));

    let many_items: Vec<_> = (1..=45)
        .map(|i| json!({"name": format!("Mục số {i} mô tả dài bằng tiếng Việt có dấu để tự xuống dòng"), "qty": i, "price": 10_000}))
        .collect();
    let multi = exec("tao-hoa-don-ban-hang", json!({"items": many_items}));
    let multi_doc = lopdf::Document::load_mem(&multi.artifacts[0].bytes).unwrap();
    assert!(multi_doc.get_pages().len() >= 2);
}
