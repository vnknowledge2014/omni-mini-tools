//! Design, CSS, color, SVG, font and responsive-scale tools.

mod calc;
mod color;
mod css;
mod svg_font;

use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::Value;

pub const SLUGS: &[&str] = &[
    "color-picker",
    "css-gradient-generator",
    "css-box-shadow-generator",
    "css-text-shadow-generator",
    "css-border-radius-generator",
    "css-glassmorphism-generator",
    "css-neumorphism-generator",
    "css-neobrutalism-generator",
    "svg-blob-generator",
    "grain-background-generator",
    "css-button-generator",
    "color-palette-generator",
    "color-contrast-checker",
    "type-scale-calculator",
    "fluid-typography-calculator",
    "spacing-scale-calculator",
    "aspect-ratio-calculator",
    "print-dpi-calculator",
    "optimize-svg",
    "analyze-svg",
    "svg-converter",
    "font-inspector",
    "font-pairing",
    "css-clamp-generator",
    "px-to-rem",
    "css-grid-calculator",
    "px-to-vw",
    "golden-ratio-calculator",
    "format-css",
    "css-playground",
];

/// Run a design tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "color-picker" => color::run_color_picker(input),
        "color-palette-generator" => color::run_color_palette(input),
        "color-contrast-checker" => color::run_contrast_checker(input),
        "css-gradient-generator"
        | "css-box-shadow-generator"
        | "css-text-shadow-generator"
        | "css-border-radius-generator"
        | "css-glassmorphism-generator"
        | "css-neumorphism-generator"
        | "css-neobrutalism-generator"
        | "grain-background-generator"
        | "css-button-generator" => css::run_css_tool(slug, input),
        "format-css" => css::run_css_beautifier(input),
        "css-playground" => css::run_css_playground(input),
        "svg-blob-generator" => svg_font::run_blob(input),
        "optimize-svg" => svg_font::run_svg_optimizer(input),
        "analyze-svg" => svg_font::run_svg_analyzer(input),
        "svg-converter" => svg_font::run_svg_converter(input),
        "font-inspector" => svg_font::run_font_inspector(input, opts),
        "font-pairing" => svg_font::run_font_pairing(input, opts),
        "type-scale-calculator" => calc::run_type_scale(input, false),
        "fluid-typography-calculator" => calc::run_type_scale(input, true),
        "spacing-scale-calculator" => calc::run_spacing(input),
        "aspect-ratio-calculator" => calc::run_aspect_ratio(input),
        "print-dpi-calculator" => calc::run_dpi(input),
        "css-clamp-generator" => calc::run_clamp(input),
        "px-to-rem" => calc::run_px_rem(input),
        "css-grid-calculator" => calc::run_grid(input),
        "px-to-vw" => calc::run_px_vw(input),
        "golden-ratio-calculator" => calc::run_golden(input),
        _ => Err(ToolError::new(
            ErrorCode::NotFound,
            format!("design handler does not support `{slug}`"),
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
            "analyze-svg",
            &json!({"svg": r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0L10 10" fill="#ff0000"/><script>alert(1)</script></svg>"##}),
            &ExecuteOptions::default(),
        )
        .expect("inspect");
        assert_eq!(insp.result["paths"], 1);
        assert_eq!(insp.result["safe"], false);

        let blob = run(
            "svg-blob-generator",
            &json!({"points": 8, "seed": 5}),
            &ExecuteOptions::default(),
        )
        .expect("blob");
        assert!(blob.result["path"].as_str().unwrap_or("").contains(" C"));
    }

    #[test]
    fn font_134_vietnamese_and_css_formatter_minifier() {
        let font = run(
            "font-inspector",
            &json!({"file_base64": STANDARD.encode(NOTO_SANS_TTF)}),
            &ExecuteOptions::default(),
        )
        .expect("font");
        assert_eq!(font.result["vietnamese_total"], 134);
        assert_eq!(font.result["vietnamese_coverage_count"], 134);
        assert_eq!(font.result["vietnamese_supported"], true);

        let mini = run(
            "format-css",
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
            "aspect-ratio-calculator",
            &json!({"width": 1920, "height": 1080}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(ar.result["ratio"], "16:9");
        let cl = run(
            "css-clamp-generator",
            &json!({"min": 16, "max": 32, "min_vw": 320, "max_vw": 1280}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert!(cl.result["clamp"].as_str().unwrap().contains("vw"));
        let ts = run(
            "type-scale-calculator",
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
                "optimize-svg" | "analyze-svg" | "svg-converter" => {
                    json!({"svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\"><text x=\"2\" y=\"16\">Xin chào</text><g></g></svg>"})
                }
                "font-inspector" => json!({"file_base64": STANDARD.encode(NOTO_SANS_TTF)}),
                "format-css" | "css-playground" => json!({"text": ".a{color:red;}"}),
                _ => json!({}),
            };
            let out = run(slug, &input, &ExecuteOptions::default()).expect(slug);
            assert!(!out.result.is_null());
        }

        let named = run(
            "color-picker",
            &json!({"color": "rebeccapurple"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(named.result["hex"], "#663399");
        assert_eq!(named.result["named"], "rebeccapurple");

        let pal = run(
            "color-palette-generator",
            &json!({"color": "#0f766e", "mode": "triadic"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert!(pal.result["css"].as_str().unwrap().starts_with(":root"));
        assert_eq!(pal.artifacts.len(), 2);

        let grad = run(
            "css-gradient-generator",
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
            "css-glassmorphism-generator",
            &json!({"blur": 20, "opacity": 0.3}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert!(glass.result["css"]
            .as_str()
            .unwrap()
            .contains("-webkit-backdrop-filter"));

        let opt = run(
            "optimize-svg",
            &json!({"svg": "<!-- c --><svg><g></g><rect width=\"1.2345\" height=\"1\"/></svg>"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let opt_s = opt.result["text"].as_str().unwrap();
        assert!(opt_s.starts_with("<svg>"));
        assert!(!opt_s.contains("<g>"));

        let conv = run("svg-converter", &json!({"svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"64\" height=\"24\"><text x=\"2\" y=\"16\">Chào</text></svg>"}), &ExecuteOptions::default()).unwrap();
        assert!(conv.result["tsx"].as_str().unwrap().contains("SVGProps"));
        assert!(conv.artifacts[0]
            .bytes
            .starts_with(&[0x89, b'P', b'N', b'G']));

        let fmt = run(
            "format-css",
            &json!({"text": ".a:hover{color:red;}"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let fmt_s = fmt.result["text"].as_str().unwrap();
        assert!(fmt_s.contains(".a:hover {"));
        assert!(fmt_s.contains("color: red;"));
    }
}
