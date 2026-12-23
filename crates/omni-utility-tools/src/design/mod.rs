//! Design, CSS, color, SVG, font and responsive-scale tools.

mod calc;
mod color;
mod css;
mod svg_font;

use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::Value;

pub const SLUGS: &[&str] = &[
    "chon-mau",
    "tao-gradient-css",
    "tao-bong-do-css",
    "bong-chu-css",
    "bo-goc-css",
    "hieu-ung-kinh-mo",
    "tao-neumorphism",
    "phong-cach-neo-brutalism",
    "tao-blob-svg",
    "nen-nhieu-hat",
    "tao-nut-css",
    "tao-bang-mau",
    "kiem-tra-tuong-phan",
    "thang-co-chu",
    "co-chu-co-gian",
    "thang-khoang-cach",
    "tinh-ty-le-khung-hinh",
    "tinh-dpi-in-an",
    "toi-uu-svg",
    "phan-tich-svg",
    "chuyen-doi-svg",
    "kiem-tra-font",
    "phoi-font-chu",
    "tao-clamp-css",
    "doi-px-sang-rem",
    "tinh-luoi-cot",
    "doi-px-sang-vw",
    "ty-le-vang",
    "lam-dep-css",
    "san-choi-css",
];

/// Run a design tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "chon-mau" => color::run_chon_mau(input),
        "tao-bang-mau" => color::run_bang_mau(input),
        "kiem-tra-tuong-phan" => color::run_tuong_phan(input),
        "tao-gradient-css"
        | "tao-bong-do-css"
        | "bong-chu-css"
        | "bo-goc-css"
        | "hieu-ung-kinh-mo"
        | "tao-neumorphism"
        | "phong-cach-neo-brutalism"
        | "nen-nhieu-hat"
        | "tao-nut-css" => css::run_css_tool(slug, input),
        "lam-dep-css" => css::run_lam_dep_css(input),
        "san-choi-css" => css::run_san_choi_css(input),
        "tao-blob-svg" => svg_font::run_blob(input),
        "toi-uu-svg" => svg_font::run_toi_uu_svg(input),
        "phan-tich-svg" => svg_font::run_phan_tich_svg(input),
        "chuyen-doi-svg" => svg_font::run_chuyen_doi_svg(input),
        "kiem-tra-font" => svg_font::run_kiem_tra_font(input, opts),
        "phoi-font-chu" => svg_font::run_phoi_font(input, opts),
        "thang-co-chu" => calc::run_type_scale(input, false),
        "co-chu-co-gian" => calc::run_type_scale(input, true),
        "thang-khoang-cach" => calc::run_spacing(input),
        "tinh-ty-le-khung-hinh" => calc::run_aspect_ratio(input),
        "tinh-dpi-in-an" => calc::run_dpi(input),
        "tao-clamp-css" => calc::run_clamp(input),
        "doi-px-sang-rem" => calc::run_px_rem(input),
        "tinh-luoi-cot" => calc::run_grid(input),
        "doi-px-sang-vw" => calc::run_px_vw(input),
        "ty-le-vang" => calc::run_golden(input),
        _ => Err(ToolError::new(
            ErrorCode::NotFound,
            format!("design handler không có `{slug}`"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::NOTO_SANS_TTF;
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use serde_json::json;

    #[test]
    fn svg_empty_and_security_and_blob_bezier() {
        let insp = run(
            "phan-tich-svg",
            &json!({"svg": r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0L10 10" fill="#ff0000"/><script>alert(1)</script></svg>"##}),
            &ExecuteOptions::default(),
        )
        .expect("inspect");
        assert_eq!(insp.result["paths"], 1);
        assert_eq!(insp.result["safe"], false);

        let blob = run(
            "tao-blob-svg",
            &json!({"points": 8, "seed": 5}),
            &ExecuteOptions::default(),
        )
        .expect("blob");
        assert!(blob.result["path"].as_str().unwrap_or("").contains(" C"));
    }

    #[test]
    fn font_134_vietnamese_and_css_formatter_minifier() {
        let font = run(
            "kiem-tra-font",
            &json!({"file_base64": STANDARD.encode(NOTO_SANS_TTF)}),
            &ExecuteOptions::default(),
        )
        .expect("font");
        assert_eq!(font.result["vietnamese_total"], 134);
        assert_eq!(font.result["vietnamese_coverage_count"], 134);
        assert_eq!(font.result["vietnamese_supported"], true);

        let mini = run(
            "lam-dep-css",
            &json!({"text": "/* drop */ /*! keep */ .a :hover { content: \"a; b\"; color: 0px; }", "mode": "minify"}),
            &ExecuteOptions::default(),
        )
        .expect("minify");
        let s = mini.result["text"].as_str().unwrap_or("");
        assert!(s.contains("/*! keep */"));
        assert!(!s.contains("drop"));
        assert!(s.contains(".a :hover"));
        assert!(s.contains("\"a; b\""));
    }

    #[test]
    fn design_calcs_aspect_clamp_type_scale() {
        let ar = run(
            "tinh-ty-le-khung-hinh",
            &json!({"width": 1920, "height": 1080}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(ar.result["ratio"], "16:9");
        let cl = run(
            "tao-clamp-css",
            &json!({"min": 16, "max": 32, "min_vw": 320, "max_vw": 1280}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert!(cl.result["clamp"].as_str().unwrap().contains("vw"));
        let ts = run(
            "thang-co-chu",
            &json!({"base": 20, "ratio": 1.25}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let base_step = ts.result["scale"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["step"] == 0)
            .unwrap();
        assert_eq!(base_step["rem"], 1.25);
    }

    #[test]
    fn all_30_design_slugs_and_color_css_svg_font() {
        for &slug in SLUGS {
            let input = match slug {
                "toi-uu-svg" | "phan-tich-svg" | "chuyen-doi-svg" => {
                    json!({"svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\"><text x=\"2\" y=\"16\">Xin chào</text><g></g></svg>"})
                }
                "kiem-tra-font" => json!({"file_base64": STANDARD.encode(NOTO_SANS_TTF)}),
                "lam-dep-css" | "san-choi-css" => json!({"text": ".a{color:red;}"}),
                _ => json!({}),
            };
            let out = run(slug, &input, &ExecuteOptions::default()).expect(slug);
            assert!(!out.result.is_null());
        }

        let named = run(
            "chon-mau",
            &json!({"color": "rebeccapurple"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(named.result["hex"], "#663399");
        assert_eq!(named.result["named"], "rebeccapurple");

        let pal = run(
            "tao-bang-mau",
            &json!({"color": "#0f766e", "mode": "triadic"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert!(pal.result["css"].as_str().unwrap().starts_with(":root"));
        assert_eq!(pal.artifacts.len(), 2);

        let grad = run(
            "tao-gradient-css",
            &json!({"type": "conic", "export_png": true}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert!(grad.result["gradient"]
            .as_str()
            .unwrap()
            .contains("conic-gradient"));
        assert_eq!(grad.artifacts[0].mime, "image/png");

        let glass = run(
            "hieu-ung-kinh-mo",
            &json!({"blur": 20, "opacity": 0.3}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert!(glass.result["css"]
            .as_str()
            .unwrap()
            .contains("-webkit-backdrop-filter"));

        let opt = run(
            "toi-uu-svg",
            &json!({"svg": "<!-- c --><svg><g></g><rect width=\"1.2345\" height=\"1\"/></svg>"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let opt_s = opt.result["text"].as_str().unwrap();
        assert!(opt_s.starts_with("<svg>"));
        assert!(!opt_s.contains("<g>"));

        let conv = run("chuyen-doi-svg", &json!({"svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"64\" height=\"24\"><text x=\"2\" y=\"16\">Chào</text></svg>"}), &ExecuteOptions::default()).unwrap();
        assert!(conv.result["tsx"].as_str().unwrap().contains("SVGProps"));
        assert!(conv.artifacts[0]
            .bytes
            .starts_with(&[0x89, b'P', b'N', b'G']));

        let fmt = run(
            "lam-dep-css",
            &json!({"text": ".a:hover{color:red;}"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let fmt_s = fmt.result["text"].as_str().unwrap();
        assert!(fmt_s.contains(".a:hover {"));
        assert!(fmt_s.contains("color: red;"));
    }
}
