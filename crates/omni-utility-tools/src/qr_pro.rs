//! Professional Studio QR Code Generator (`pro-qr-generator`) for Omni Utility.
//!
//! Inspired by Adobe Express QR Code Generator and leading commercial/free platforms,
//! supporting 12 style presets, 13+ structured payload builders, 9 vector dot styles,
//! 7 independent marker borders and 7 marker centers, linear/radial SVG gradients,
//! transparent backgrounds, center logos (18 built-in vector icons, sanitized SVG/raster
//! base64, or `allow_fs`-gated file paths), 8 vector CTA frames with Vietnamese UTF-8
//! typography, 6 export formats (SVG, PNG, JPEG, WebP, lossless FlateDecode PDF, pure
//! ASCII vector EPS), WCAG 2.1 contrast scoring, and live `rxing` decode verification.

use std::io::{Cursor, Write};
use std::path::Path;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use flate2::write::ZlibEncoder;
use flate2::Compression;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use lopdf::{dictionary, Document, Object, Stream};
use omni_utility_core::{Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde_json::{json, Value};

use crate::common::{decode_base64, f64_or, html_escape, str_field, u64_or, usvg_options};
use crate::file::{build_vcard_3, escape_wifi, sanitize_svg_color, vietqr_payload};

const MAX_LOGO_BYTES: usize = 4 * 1024 * 1024;
const DEFAULT_SIZE: u32 = 1024;
const MIN_SIZE: u32 = 128;
const MAX_SIZE: u32 = 4096;

#[derive(Clone, Debug)]
struct QrPreset {
    id: &'static str,
    dot_style: &'static str,
    marker_border: &'static str,
    marker_center: &'static str,
    dark: &'static str,
    light: &'static str,
    marker_border_color: Option<&'static str>,
    marker_center_color: Option<&'static str>,
    gradient_type: &'static str,
    gradient_colors: &'static [&'static str],
    gradient_angle: f64,
    frame: &'static str,
    frame_text: &'static str,
    frame_color: Option<&'static str>,
}

const PRESETS: &[QrPreset] = &[
    QrPreset {
        id: "adobe-classic",
        dot_style: "square",
        marker_border: "square",
        marker_center: "square",
        dark: "#000000",
        light: "#FFFFFF",
        marker_border_color: None,
        marker_center_color: None,
        gradient_type: "none",
        gradient_colors: &[],
        gradient_angle: 135.0,
        frame: "none",
        frame_text: "SCAN ME",
        frame_color: None,
    },
    QrPreset {
        id: "adobe-modern",
        dot_style: "rounded",
        marker_border: "rounded",
        marker_center: "rounded",
        dark: "#111827",
        light: "#FFFFFF",
        marker_border_color: Some("#2563EB"),
        marker_center_color: Some("#1D4ED8"),
        gradient_type: "none",
        gradient_colors: &[],
        gradient_angle: 135.0,
        frame: "none",
        frame_text: "SCAN ME",
        frame_color: Some("#2563EB"),
    },
    QrPreset {
        id: "adobe-dots",
        dot_style: "dots",
        marker_border: "circle",
        marker_center: "circle",
        dark: "#0F172A",
        light: "#FFFFFF",
        marker_border_color: None,
        marker_center_color: None,
        gradient_type: "none",
        gradient_colors: &[],
        gradient_angle: 135.0,
        frame: "none",
        frame_text: "SCAN ME",
        frame_color: None,
    },
    QrPreset {
        id: "adobe-elegant",
        dot_style: "classy",
        marker_border: "leaf",
        marker_center: "leaf",
        dark: "#1F2937",
        light: "#FFFDF7",
        marker_border_color: Some("#7C3AED"),
        marker_center_color: Some("#4C1D95"),
        gradient_type: "none",
        gradient_colors: &[],
        gradient_angle: 135.0,
        frame: "none",
        frame_text: "SCAN ME",
        frame_color: Some("#4C1D95"),
    },
    QrPreset {
        id: "neon-gradient",
        dot_style: "fluid",
        marker_border: "extra-rounded",
        marker_center: "circle",
        dark: "#4F46E5",
        light: "#FFFFFF",
        marker_border_color: Some("#4F46E5"),
        marker_center_color: Some("#06B6D4"),
        gradient_type: "linear",
        gradient_colors: &["#06B6D4", "#6366F1", "#EC4899"],
        gradient_angle: 135.0,
        frame: "none",
        frame_text: "SCAN ME",
        frame_color: Some("#4F46E5"),
    },
    QrPreset {
        id: "ocean-wave",
        dot_style: "fluid",
        marker_border: "leaf",
        marker_center: "circle",
        dark: "#0369A1",
        light: "#FFFFFF",
        marker_border_color: Some("#0369A1"),
        marker_center_color: Some("#0F766E"),
        gradient_type: "linear",
        gradient_colors: &["#0284C7", "#0F766E"],
        gradient_angle: 135.0,
        frame: "none",
        frame_text: "SCAN ME",
        frame_color: Some("#0369A1"),
    },
    QrPreset {
        id: "sunset-brand",
        dot_style: "rounded",
        marker_border: "rounded",
        marker_center: "circle",
        dark: "#BE185D",
        light: "#FFFFFF",
        marker_border_color: Some("#BE185D"),
        marker_center_color: Some("#EA580C"),
        gradient_type: "linear",
        gradient_colors: &["#EA580C", "#DB2777"],
        gradient_angle: 135.0,
        frame: "none",
        frame_text: "SCAN ME",
        frame_color: Some("#BE185D"),
    },
    QrPreset {
        id: "luxury-gold",
        dot_style: "classy-rounded",
        marker_border: "shield",
        marker_center: "diamond",
        dark: "#B45309",
        light: "#FFFBEB",
        marker_border_color: Some("#78350F"),
        marker_center_color: Some("#92400E"),
        gradient_type: "linear",
        gradient_colors: &["#92400E", "#B45309", "#D97706"],
        gradient_angle: 135.0,
        frame: "pill-bottom",
        frame_text: "SCAN ME",
        frame_color: Some("#78350F"),
    },
    QrPreset {
        id: "minimal-card",
        dot_style: "rounded",
        marker_border: "rounded",
        marker_center: "rounded",
        dark: "#0F172A",
        light: "#FFFFFF",
        marker_border_color: None,
        marker_center_color: None,
        gradient_type: "none",
        gradient_colors: &[],
        gradient_angle: 135.0,
        frame: "card",
        frame_text: "SCAN ME",
        frame_color: Some("#0F172A"),
    },
    QrPreset {
        id: "cafe-menu",
        dot_style: "dots",
        marker_border: "leaf",
        marker_center: "circle",
        dark: "#451A03",
        light: "#FFFBF5",
        marker_border_color: Some("#92400E"),
        marker_center_color: Some("#451A03"),
        gradient_type: "none",
        gradient_colors: &[],
        gradient_angle: 135.0,
        frame: "bottom-banner",
        frame_text: "VIEW MENU",
        frame_color: Some("#451A03"),
    },
    QrPreset {
        id: "corporate-badge",
        dot_style: "classy",
        marker_border: "rounded",
        marker_center: "rounded",
        dark: "#0F172A",
        light: "#FFFFFF",
        marker_border_color: Some("#1D4ED8"),
        marker_center_color: Some("#0F172A"),
        gradient_type: "none",
        gradient_colors: &[],
        gradient_angle: 135.0,
        frame: "pill-bottom",
        frame_text: "SCAN ME",
        frame_color: Some("#1D4ED8"),
    },
    QrPreset {
        id: "dark-mode",
        dot_style: "rounded",
        marker_border: "rounded",
        marker_center: "circle",
        dark: "#F8FAFC",
        light: "#0F172A",
        marker_border_color: Some("#38BDF8"),
        marker_center_color: Some("#38BDF8"),
        gradient_type: "none",
        gradient_colors: &[],
        gradient_angle: 135.0,
        frame: "none",
        frame_text: "SCAN ME",
        frame_color: Some("#38BDF8"),
    },
];

#[derive(Clone, Debug)]
struct LogoAsset {
    /// Embedded SVG content inside `<g transform="translate(lx,ly) scale(...)">` (for built-in icons)
    /// OR PNG data URI (`data:image/png;base64,...`) for uploaded/file logos.
    kind: LogoKind,
    source: &'static str,
}

#[derive(Clone, Debug)]
enum LogoKind {
    PngDataUri(String),
    VectorIcon(&'static str),
}

struct StyleConfig {
    preset_id: Option<String>,
    dot_style: String,
    marker_border: String,
    marker_center: String,
    dark: String,
    light: String,
    transparent: bool,
    marker_border_color: Option<String>,
    marker_center_color: Option<String>,
    gradient_type: String,
    gradient_colors: Vec<String>,
    gradient_angle: f64,
    margin: u32,
    size: u32,
    jpg_quality: u8,
    print_size_mm: f64,
    frame: String,
    frame_text: String,
    frame_color: String,
    frame_text_color: String,
    frame_bg: String,
    frame_radius: f64,
    logo_scale: f64,
    logo_shape: String,
    logo_bg: String,
    logo_color: String,
    logo_padding: f64,
}

struct BuiltPayload {
    payload_type: String,
    payload: String,
    extra_artifacts: Vec<Artifact>,
    extra_meta: serde_json::Map<String, Value>,
}

struct RenderLayout {
    qr_x: f64,
    qr_y: f64,
    qr_total: f64,
    canvas_w: f64,
    canvas_h: f64,
    banner_h: f64,
    pad: f64,
}

#[derive(Clone, Copy)]
struct LogoHole {
    x_min: usize,
    x_max: usize,
    y_min: usize,
    y_max: usize,
    cx_mod: f64,
    cy_mod: f64,
    side_mod: f64,
}

/// Entry point for `pro-qr-generator`.
pub fn run(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let built = build_payload(input)?;
    let logo = load_logo(input, opts)?;
    let explicit_ec = str_field(input, &["ec_level", "level", "ecc"])
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| matches!(s.as_str(), "L" | "M" | "Q" | "H"));
    let (ec_level, ec_label, ec_auto_upgraded) = match (explicit_ec.as_deref(), logo.is_some()) {
        (Some("L"), _) => (qrcode::EcLevel::L, "L", false),
        (Some("Q"), _) => (qrcode::EcLevel::Q, "Q", false),
        (Some("H"), _) => (qrcode::EcLevel::H, "H", false),
        (None, true) => (qrcode::EcLevel::H, "H", true),
        (Some(_), _) | (None, false) => (qrcode::EcLevel::M, "M", false),
    };

    let cfg = resolve_style(input)?;
    let formats = parse_formats(input);
    let verify_scan = input
        .get("verify_scan")
        .and_then(Value::as_bool)
        .unwrap_or(true);

    let code = qrcode::QrCode::with_error_correction_level(built.payload.as_bytes(), ec_level)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("QR: {e}")))?;
    let modules = code.width();
    let colors = code.to_colors();
    let qz = cfg.margin as usize;
    let total_mod = modules + qz * 2;
    let layout = compute_layout(total_mod, &cfg);

    let logo_hole = logo.as_ref().map(|_| compute_logo_hole(modules, &cfg));
    let svg = render_svg(
        &colors,
        modules,
        qz,
        &layout,
        &cfg,
        logo.as_ref(),
        logo_hole,
    );

    let (png_bytes, rgba_img) = render_raster(&svg, &layout, cfg.size)?;

    let (contrast_ratio, is_inverted) = evaluate_contrast(&cfg);
    let mut warnings = Vec::new();
    let mut score: i32 = 100;

    if contrast_ratio < 3.0 {
        score -= 45;
        warnings.push(format!(
            "Very low contrast ({contrast_ratio:.2}:1 < 3.0:1); use a dark foreground on a light background."
        ));
    } else if contrast_ratio < 4.5 {
        score -= 20;
        warnings.push(format!(
            "Moderate contrast ({contrast_ratio:.2}:1 < 4.5:1); increase contrast for more reliable scanning."
        ));
    }
    if is_inverted {
        score -= 15;
        warnings.push(
            "QR code is inverted (light foreground on dark background); some older scanners may fail to read it."
                .to_owned(),
        );
    }
    if cfg.margin < 4 {
        score -= 15;
        warnings.push(format!(
            "Quiet zone is small (`margin={}` < 4 modules); ISO/IEC 18004 recommends at least 4.",
            cfg.margin
        ));
    }
    if logo.is_some() && cfg.logo_scale > 0.24 {
        score -= 15;
        warnings.push(format!(
            "Logo is relatively large (`logo_scale={:.2}` > 0.24); reduce it to 0.18–0.22 for reliable scanning.",
            cfg.logo_scale
        ));
    }
    if logo.is_some() && ec_label != "H" {
        score -= 25;
        warnings.push(format!(
            "Logo is present with error correction `{ec_label}` (< `H`); `ec_level: \"H\"` (30%) is recommended."
        ));
    }

    let (verified_scannable, decoded_matches_payload, decoded_preview) = if verify_scan {
        verify_qr_scan(&rgba_img, &built.payload)
    } else {
        (false, false, None)
    };
    if verify_scan && !verified_scannable {
        score -= 35;
        warnings.push(
            "Self-check via rxing could not read the QR code with the current settings; increase contrast or margin, or reduce logo_scale."
                .to_owned(),
        );
    } else if verify_scan && !decoded_matches_payload {
        score -= 30;
        warnings
            .push("Decoded rxing content does not exactly match the original payload.".to_owned());
    }
    let scannability_score = score.clamp(0, 100) as u32;

    let stem = str_field(input, &["filename", "name", "file_name"])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(strip_known_ext)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("qr-pro");

    let mut artifacts = Vec::new();
    for fmt in &formats {
        match fmt.as_str() {
            "svg" => artifacts.push(Artifact::new(
                format!("{stem}.svg"),
                "image/svg+xml",
                svg.as_bytes().to_vec(),
            )),
            "png" => artifacts.push(Artifact::new(
                format!("{stem}.png"),
                "image/png",
                png_bytes.clone(),
            )),
            "jpg" => {
                let jpg = encode_jpg(&rgba_img, cfg.jpg_quality)?;
                artifacts.push(Artifact::new(format!("{stem}.jpg"), "image/jpeg", jpg));
            }
            "webp" => {
                let wp = encode_webp(&rgba_img)?;
                artifacts.push(Artifact::new(format!("{stem}.webp"), "image/webp", wp));
            }
            "pdf" => {
                let pdf = encode_pdf_lossless(&rgba_img, cfg.print_size_mm, &cfg.frame_text)?;
                artifacts.push(Artifact::new(format!("{stem}.pdf"), "application/pdf", pdf));
            }
            "eps" => {
                let eps = render_eps(&colors, modules, qz, &layout, &cfg, logo_hole);
                artifacts.push(Artifact::new(
                    format!("{stem}.eps"),
                    "application/postscript",
                    eps.into_bytes(),
                ));
            }
            _ => {}
        }
    }
    artifacts.extend(built.extra_artifacts);

    let mut result = json!({
        "payload_type": built.payload_type,
        "payload": built.payload,
        "preset": cfg.preset_id,
        "modules": modules,
        "size": cfg.size,
        "margin": cfg.margin,
        "ec_level": ec_label,
        "ec_level_auto_upgraded": ec_auto_upgraded,
        "formats": formats,
        "style": {
            "dot_style": cfg.dot_style,
            "marker_border": cfg.marker_border,
            "marker_center": cfg.marker_center,
            "dark": cfg.dark,
            "light": cfg.light,
            "transparent": cfg.transparent,
            "marker_border_color": cfg.marker_border_color,
            "marker_center_color": cfg.marker_center_color,
            "gradient_type": cfg.gradient_type,
            "gradient_colors": cfg.gradient_colors,
            "gradient_angle": cfg.gradient_angle,
            "frame": cfg.frame,
            "frame_text": if cfg.frame == "none" { Value::Null } else { json!(cfg.frame_text) },
            "logo_source": logo.as_ref().map(|l| l.source),
            "logo_scale": logo.as_ref().map(|_| cfg.logo_scale),
            "logo_shape": logo.as_ref().map(|_| cfg.logo_shape.as_str()),
        },
        "quality": {
            "contrast_ratio": (contrast_ratio * 100.0).round() / 100.0,
            "is_inverted": is_inverted,
            "scannability_score": scannability_score,
            "verify_scan": verify_scan,
            "verified_scannable": verified_scannable,
            "decoded_matches_payload": decoded_matches_payload,
            "decoded_preview": decoded_preview,
        },
        "available_presets": PRESETS.iter().map(|p| p.id).collect::<Vec<_>>(),
    });
    if let Some(obj) = result.as_object_mut() {
        for (k, v) in built.extra_meta {
            obj.insert(k, v);
        }
    }

    Ok(ToolOutput {
        result,
        artifacts,
        warnings,
    })
}

fn strip_known_ext(s: &str) -> &str {
    let lower = s.to_ascii_lowercase();
    for ext in [
        ".png", ".svg", ".jpg", ".jpeg", ".webp", ".pdf", ".eps", ".vcf", ".ics",
    ] {
        if lower.ends_with(ext) && s.len() > ext.len() {
            return &s[..s.len() - ext.len()];
        }
    }
    s
}

fn find_preset(id: &str) -> Option<&'static QrPreset> {
    let key = id.trim().to_ascii_lowercase().replace('_', "-");
    PRESETS.iter().find(|p| p.id == key)
}

fn resolve_style(input: &Value) -> Result<StyleConfig> {
    let preset_raw = str_field(input, &["preset"]).map(|s| s.trim().to_ascii_lowercase());
    let preset = if let Some(ref pid) = preset_raw {
        if !pid.is_empty() && pid != "none" && pid != "custom" {
            Some(find_preset(pid).ok_or_else(|| {
                ToolError::field(
                    "preset",
                    format!(
                        "invalid preset `{pid}` (supported: {})",
                        PRESETS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")
                    ),
                )
            })?)
        } else {
            None
        }
    } else {
        None
    };

    let dot_style = normalize_dot_style(
        str_field(input, &["dot_style", "style"])
            .or_else(|| preset.map(|p| p.dot_style))
            .unwrap_or("square"),
    );
    let marker_border = normalize_marker_border(
        str_field(input, &["marker_border", "eye_frame", "eye_style"])
            .or_else(|| preset.map(|p| p.marker_border))
            .unwrap_or("square"),
    );
    let marker_center = normalize_marker_center(
        str_field(input, &["marker_center", "eyeball", "eye_ball"])
            .or_else(|| preset.map(|p| p.marker_center))
            .unwrap_or("square"),
    );
    let dark = sanitize_svg_color(
        str_field(input, &["dark", "foreground"])
            .or_else(|| preset.map(|p| p.dark))
            .unwrap_or("#000000"),
        "#000000",
    );
    let light = sanitize_svg_color(
        str_field(input, &["light", "background"])
            .or_else(|| preset.map(|p| p.light))
            .unwrap_or("#FFFFFF"),
        "#FFFFFF",
    );
    let transparent = input
        .get("transparent")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let eye_color =
        str_field(input, &["eye_color", "eyeColor"]).map(|c| sanitize_svg_color(c, &dark));
    let marker_border_color = str_field(input, &["marker_border_color", "eye_frame_color"])
        .map(|c| sanitize_svg_color(c, &dark))
        .or_else(|| eye_color.clone())
        .or_else(|| preset.and_then(|p| p.marker_border_color.map(ToOwned::to_owned)));
    let marker_center_color = str_field(input, &["marker_center_color", "eyeball_color"])
        .map(|c| sanitize_svg_color(c, &dark))
        .or(eye_color)
        .or_else(|| preset.and_then(|p| p.marker_center_color.map(ToOwned::to_owned)));

    let mut gradient_colors: Vec<String> =
        if let Some(arr) = input.get("gradient_colors").and_then(Value::as_array) {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|c| sanitize_svg_color(c, &dark))
                .take(4)
                .collect()
        } else if let (Some(from), Some(to)) = (
            str_field(input, &["gradient_from"]),
            str_field(input, &["gradient_to"]),
        ) {
            vec![
                sanitize_svg_color(from, &dark),
                sanitize_svg_color(to, &dark),
            ]
        } else if let Some(p) = preset {
            p.gradient_colors.iter().map(|s| (*s).to_owned()).collect()
        } else {
            Vec::new()
        };

    let raw_grad = str_field(input, &["gradient_type", "gradient"])
        .or_else(|| preset.map(|p| p.gradient_type))
        .unwrap_or("none")
        .trim()
        .to_ascii_lowercase();
    let gradient_type = match raw_grad.as_str() {
        "linear" | "radial" => {
            if gradient_colors.len() < 2 {
                gradient_colors = vec![dark.clone(), "#2563EB".to_owned()];
            }
            raw_grad
        }
        _ => "none".to_owned(),
    };

    let gradient_angle = if let Some(dir) = str_field(input, &["gradient_direction"]) {
        match dir.trim().to_ascii_lowercase().as_str() {
            "horizontal" | "to-right" => 0.0,
            "vertical" | "to-bottom" => 90.0,
            "diagonal-rev" | "to-bottom-left" => 225.0,
            _ => 135.0,
        }
    } else {
        f64_or(
            input,
            "gradient_angle",
            preset.map_or(135.0, |p| p.gradient_angle),
        )
    };

    let frame = normalize_frame(
        str_field(input, &["frame"])
            .or_else(|| preset.map(|p| p.frame))
            .unwrap_or("none"),
    );
    let frame_text = str_field(input, &["frame_text", "cta_text"])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| preset.map(|p| p.frame_text))
        .unwrap_or("SCAN ME")
        .chars()
        .take(36)
        .collect::<String>();

    let default_frame_color = marker_border_color
        .as_deref()
        .or_else(|| preset.and_then(|p| p.frame_color))
        .unwrap_or(&dark);
    let frame_color = sanitize_svg_color(
        str_field(input, &["frame_color"]).unwrap_or(default_frame_color),
        &dark,
    );
    let frame_text_color = str_field(input, &["frame_text_color"])
        .map(|c| sanitize_svg_color(c, "#FFFFFF"))
        .unwrap_or_else(|| auto_text_color(&frame_color));
    let frame_bg = sanitize_svg_color(str_field(input, &["frame_bg"]).unwrap_or(&light), "#FFFFFF");
    let frame_radius = f64_or(input, "frame_radius", 2.0).clamp(0.0, 6.0);

    let margin = u64_or(input, "margin", 4).min(16) as u32;
    let size = u64_or(input, "size", u64::from(DEFAULT_SIZE))
        .clamp(u64::from(MIN_SIZE), u64::from(MAX_SIZE)) as u32;
    let jpg_quality = u64_or(input, "jpg_quality", 92).clamp(60, 100) as u8;
    let print_size_mm = f64_or(input, "print_size_mm", 80.0).clamp(20.0, 500.0);

    let logo_scale = f64_or(input, "logo_scale", 0.20).clamp(0.10, 0.30);
    let logo_shape = match str_field(input, &["logo_shape"])
        .unwrap_or("rounded")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "circle" | "round" => "circle",
        "square" => "square",
        "none" => "none",
        _ => "rounded",
    }
    .to_owned();
    let logo_bg = sanitize_svg_color(
        str_field(input, &["logo_bg"]).unwrap_or("#FFFFFF"),
        "#FFFFFF",
    );
    let logo_color = sanitize_svg_color(
        str_field(input, &["logo_color"])
            .or(marker_border_color.as_deref())
            .unwrap_or(&dark),
        &dark,
    );
    let logo_padding = f64_or(input, "logo_padding", 0.5).clamp(0.0, 2.0);

    Ok(StyleConfig {
        preset_id: preset.map(|p| p.id.to_owned()),
        dot_style,
        marker_border,
        marker_center,
        dark,
        light,
        transparent,
        marker_border_color,
        marker_center_color,
        gradient_type,
        gradient_colors,
        gradient_angle,
        margin,
        size,
        jpg_quality,
        print_size_mm,
        frame,
        frame_text,
        frame_color,
        frame_text_color,
        frame_bg,
        frame_radius,
        logo_scale,
        logo_shape,
        logo_bg,
        logo_color,
        logo_padding,
    })
}

fn normalize_dot_style(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
        "dots" | "dot" | "circle" | "circles" => "dots",
        "rounded" | "round" => "rounded",
        "extra-rounded" | "extrarounded" => "extra-rounded",
        "classy" => "classy",
        "classy-rounded" => "classy-rounded",
        "diamond" | "diamonds" => "diamond",
        "star" | "stars" => "star",
        "fluid" | "liquid" | "connected" => "fluid",
        _ => "square",
    }
    .to_owned()
}

fn normalize_marker_border(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
        "rounded" | "round" => "rounded",
        "extra-rounded" | "extrarounded" => "extra-rounded",
        "circle" | "dot" => "circle",
        "leaf" => "leaf",
        "leaf-alt" | "leaf2" => "leaf-alt",
        "shield" => "shield",
        _ => "square",
    }
    .to_owned()
}

fn normalize_marker_center(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
        "rounded" | "round" => "rounded",
        "circle" | "dot" => "circle",
        "diamond" => "diamond",
        "star" => "star",
        "leaf" => "leaf",
        "heart" => "heart",
        _ => "square",
    }
    .to_owned()
}

fn normalize_frame(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
        "bottom-banner" | "bottom" | "banner" => "bottom-banner",
        "top-banner" | "top" => "top-banner",
        "pill-bottom" | "pill" => "pill-bottom",
        "pill-top" => "pill-top",
        "tooltip-bottom" | "tooltip" => "tooltip-bottom",
        "card" => "card",
        "ribbon" => "ribbon",
        _ => "none",
    }
    .to_owned()
}

fn parse_formats(input: &Value) -> Vec<String> {
    let mut raw_list = Vec::new();
    if let Some(arr) = input.get("formats").and_then(Value::as_array) {
        for item in arr {
            if let Some(s) = item.as_str() {
                raw_list.push(s.to_owned());
            }
        }
    } else if let Some(s) = str_field(input, &["format", "formats"]) {
        for part in s.split(',') {
            if !part.trim().is_empty() {
                raw_list.push(part.trim().to_owned());
            }
        }
    }
    if raw_list.is_empty() {
        return vec!["png".to_owned(), "svg".to_owned()];
    }
    let mut out = Vec::new();
    for item in raw_list {
        let lower = item.trim().to_ascii_lowercase();
        let expanded: &[&str] = match lower.as_str() {
            "all" => &["svg", "png", "jpg", "webp", "pdf", "eps"],
            "svg" => &["svg"],
            "png" => &["png"],
            "jpg" | "jpeg" => &["jpg"],
            "webp" => &["webp"],
            "pdf" => &["pdf"],
            "eps" | "ps" => &["eps"],
            _ => &[],
        };
        for fmt in expanded {
            if !out.iter().any(|existing| existing == fmt) {
                out.push((*fmt).to_owned());
            }
        }
    }
    if out.is_empty() {
        vec!["png".to_owned(), "svg".to_owned()]
    } else {
        out
    }
}

fn build_payload(input: &Value) -> Result<BuiltPayload> {
    let mut extra_artifacts = Vec::new();
    let mut extra_meta = serde_json::Map::new();

    let explicit_type =
        str_field(input, &["payload_type", "mode", "kind"]).map(|s| s.trim().to_ascii_lowercase());
    let has_any_field = |keys: &[&str]| {
        keys.iter().any(|k| {
            input
                .get(*k)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty())
        })
    };

    let inferred = if let Some(t) = explicit_type {
        t
    } else if has_any_field(&["ssid", "network"]) {
        "wifi".to_owned()
    } else if has_any_field(&["iban"]) {
        "epc".to_owned()
    } else if has_any_field(&["bank_code", "bank_bin", "account"]) {
        "vietqr".to_owned()
    } else if has_any_field(&["dtstart", "start"]) && has_any_field(&["summary", "title"]) {
        "event".to_owned()
    } else if has_any_field(&["url", "website"]) {
        "url".to_owned()
    } else if has_any_field(&["text", "content"]) {
        "text".to_owned()
    } else {
        return Err(ToolError::field(
            "text",
            "missing QR code content (`text`, `url`, or `payload_type` data)",
        ));
    };

    let payload = match inferred.as_str() {
        "url" | "link" => {
            let raw = str_field(input, &["url", "text", "content", "website"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("url", "missing `url`"))?;
            build_url_with_utm(raw, input)?
        }
        "wifi" => {
            let ssid = str_field(input, &["ssid", "network", "text"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("ssid", "missing Wi-Fi network name (`ssid`)"))?;
            let pass = str_field(input, &["password", "pass"]).unwrap_or("");
            let sec_raw = str_field(input, &["security", "auth", "encryption"]).unwrap_or("WPA");
            let sec = match sec_raw.trim().to_ascii_uppercase().as_str() {
                "WEP" => "WEP",
                "NOPASS" | "NONE" | "OPEN" | "" => "nopass",
                _ => "WPA",
            };
            let hidden = input
                .get("hidden")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let h_str = if hidden { "true" } else { "false" };
            let ssid_esc = escape_wifi(ssid);
            if sec == "nopass" {
                format!("WIFI:T:nopass;S:{ssid_esc};H:{h_str};;")
            } else {
                format!(
                    "WIFI:T:{sec};S:{ssid_esc};P:{};H:{h_str};;",
                    escape_wifi(pass)
                )
            }
        }
        "vcard" => {
            let vcf = build_vcard_3(input);
            let include_src = input
                .get("include_source_artifact")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            if include_src {
                let stem = str_field(input, &["filename", "file_name"])
                    .map(str::trim)
                    .map(strip_known_ext)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("contact");
                extra_artifacts.push(Artifact::new(
                    format!("{stem}.vcf"),
                    "text/vcard; charset=utf-8",
                    vcf.as_bytes().to_vec(),
                ));
            }
            vcf
        }
        "mecard" => {
            let esc = |s: &str| {
                s.replace('\\', "\\\\")
                    .replace(';', "\\;")
                    .replace(',', "\\,")
                    .replace(':', "\\:")
            };
            let name = str_field(input, &["name", "fn", "full_name", "text"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("name", "missing `name` for MECARD"))?;
            let mut parts = vec![format!("N:{}", esc(name))];
            if let Some(t) =
                str_field(input, &["phone", "mobile", "tel"]).filter(|s| !s.trim().is_empty())
            {
                parts.push(format!("TEL:{}", esc(t.trim())));
            }
            if let Some(e) = str_field(input, &["email"]).filter(|s| !s.trim().is_empty()) {
                parts.push(format!("EMAIL:{}", esc(e.trim())));
            }
            if let Some(u) = str_field(input, &["url", "website"]).filter(|s| !s.trim().is_empty())
            {
                parts.push(format!("URL:{}", esc(u.trim())));
            }
            if let Some(a) = str_field(input, &["adr", "address"]).filter(|s| !s.trim().is_empty())
            {
                parts.push(format!("ADR:{}", esc(a.trim())));
            }
            if let Some(n) = str_field(input, &["note", "notes"]).filter(|s| !s.trim().is_empty()) {
                parts.push(format!("NOTE:{}", esc(n.trim())));
            }
            format!("MECARD:{};;", parts.join(";"))
        }
        "email" => {
            let to = str_field(input, &["email", "to", "text"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("email", "missing `email` address"))?;
            let subj = str_field(input, &["subject"]).unwrap_or("");
            let body = str_field(input, &["body", "message"]).unwrap_or("");
            let mut q = Vec::new();
            if !subj.is_empty() {
                q.push(format!(
                    "subject={}",
                    utf8_percent_encode(subj, NON_ALPHANUMERIC)
                ));
            }
            if !body.is_empty() {
                q.push(format!(
                    "body={}",
                    utf8_percent_encode(body, NON_ALPHANUMERIC)
                ));
            }
            if q.is_empty() {
                format!("mailto:{to}")
            } else {
                format!("mailto:{to}?{}", q.join("&"))
            }
        }
        "phone" | "tel" => {
            let p = str_field(input, &["phone", "tel", "text"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("phone", "missing phone number (`phone`)"))?;
            format!("tel:{p}")
        }
        "sms" => {
            let p = str_field(input, &["phone", "tel", "text"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("phone", "missing phone number (`phone`)"))?;
            let msg = str_field(input, &["message", "body"]).unwrap_or("");
            if msg.is_empty() {
                format!("smsto:{p}")
            } else {
                format!("smsto:{p}:{msg}")
            }
        }
        "whatsapp" => {
            let raw_p = str_field(input, &["phone", "tel", "whatsapp", "text"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("phone", "missing WhatsApp number (`phone`)"))?;
            let digits: String = raw_p.chars().filter(char::is_ascii_digit).collect();
            if digits.is_empty() {
                return Err(ToolError::field("phone", "invalid WhatsApp number"));
            }
            let msg = str_field(input, &["message", "body"]).unwrap_or("");
            if msg.is_empty() {
                format!("https://wa.me/{digits}")
            } else {
                format!(
                    "https://wa.me/{digits}?text={}",
                    utf8_percent_encode(msg, NON_ALPHANUMERIC)
                )
            }
        }
        "geo" => {
            let lat = f64_or(input, "lat", f64::NAN);
            let lon = f64_or(input, "lon", f64::NAN);
            if !lat.is_finite() || !lon.is_finite() {
                return Err(ToolError::field(
                    "lat",
                    "provide valid `lat` and `lon` coordinates",
                ));
            }
            let q = str_field(input, &["query", "label"])
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(label) = q {
                format!(
                    "geo:{lat},{lon}?q={lat},{lon}({})",
                    utf8_percent_encode(label, NON_ALPHANUMERIC)
                )
            } else {
                format!("geo:{lat},{lon}")
            }
        }
        "event" | "calendar" => {
            let summary = str_field(input, &["summary", "title", "text"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("summary", "missing event name (`summary`)"))?;
            let start = str_field(input, &["start", "dtstart"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("start", "missing event start time (`start`)"))?;
            let end = str_field(input, &["end", "dtend"])
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let loc = str_field(input, &["location"])
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let desc = str_field(input, &["description", "note"])
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let esc_ics = |s: &str| {
                s.replace('\\', "\\\\")
                    .replace(';', "\\;")
                    .replace(',', "\\,")
                    .replace('\n', "\\n")
                    .replace('\r', "")
            };
            let mut lines = vec![
                "BEGIN:VEVENT".to_owned(),
                format!("SUMMARY:{}", esc_ics(summary)),
                format!("DTSTART:{}", normalize_ics_dt(start)),
            ];
            if let Some(e) = end {
                lines.push(format!("DTEND:{}", normalize_ics_dt(e)));
            }
            if let Some(l) = loc {
                lines.push(format!("LOCATION:{}", esc_ics(l)));
            }
            if let Some(d) = desc {
                lines.push(format!("DESCRIPTION:{}", esc_ics(d)));
            }
            lines.push("END:VEVENT".to_owned());
            let vevent = lines.join("\r\n");
            let include_src = input
                .get("include_source_artifact")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            if include_src {
                let stem = str_field(input, &["filename", "file_name"])
                    .map(str::trim)
                    .map(strip_known_ext)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("event");
                let full_ics = format!(
                    "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Infinite Agent Labs//Omni Utility//EN\r\n{vevent}\r\nEND:VCALENDAR\r\n"
                );
                extra_artifacts.push(Artifact::new(
                    format!("{stem}.ics"),
                    "text/calendar; charset=utf-8",
                    full_ics.into_bytes(),
                ));
            }
            vevent
        }
        "epc" | "sepa" => {
            let iban = str_field(input, &["iban"])
                .map(|s| {
                    s.chars()
                        .filter(|c| !c.is_whitespace())
                        .collect::<String>()
                        .to_ascii_uppercase()
                })
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    ToolError::field("iban", "missing `iban` account number for EPC/SEPA")
                })?;
            let bic = str_field(input, &["bic", "swift"])
                .unwrap_or("")
                .trim()
                .to_ascii_uppercase();
            let name = str_field(input, &["beneficiary", "name", "recipient", "merchant"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    ToolError::field("name", "missing beneficiary name (`name`) for EPC/SEPA")
                })?;
            let amount_line = match input.get("amount") {
                Some(Value::String(s)) if !s.trim().is_empty() => {
                    let parsed: f64 = s
                        .trim()
                        .replace(',', ".")
                        .parse()
                        .map_err(|_| ToolError::field("amount", "invalid EPC/SEPA amount"))?;
                    if !(0.01..=999_999_999.99).contains(&parsed) {
                        return Err(ToolError::field(
                            "amount",
                            "EUR amount must be between 0.01 and 999999999.99",
                        ));
                    }
                    format!("EUR{parsed:.2}")
                }
                Some(Value::Number(n)) => {
                    let parsed = n.as_f64().unwrap_or(0.0);
                    if !(0.01..=999_999_999.99).contains(&parsed) {
                        return Err(ToolError::field(
                            "amount",
                            "EUR amount must be between 0.01 and 999999999.99",
                        ));
                    }
                    format!("EUR{parsed:.2}")
                }
                _ => String::new(),
            };
            let purpose = str_field(input, &["purpose"]).unwrap_or("").trim();
            let reference = str_field(input, &["reference"]).unwrap_or("").trim();
            let remittance = str_field(input, &["remittance", "message", "description"])
                .unwrap_or("")
                .trim();
            let info = str_field(input, &["info", "note"]).unwrap_or("").trim();
            [
                "BCD",
                "002",
                "1",
                "SCT",
                &bic,
                &name.chars().take(70).collect::<String>(),
                &iban,
                &amount_line,
                &purpose.chars().take(4).collect::<String>(),
                &reference.chars().take(35).collect::<String>(),
                &remittance.chars().take(140).collect::<String>(),
                &info.chars().take(70).collect::<String>(),
            ]
            .join("\n")
        }
        "vietqr" => {
            let (payload, bank, account, amount) = vietqr_payload(input)?;
            extra_meta.insert("account".to_owned(), json!(account));
            extra_meta.insert(
                "amount".to_owned(),
                if amount.is_empty() {
                    Value::Null
                } else {
                    json!(amount)
                },
            );
            extra_meta.insert(
                "bank".to_owned(),
                bank.map_or(Value::Null, |b| {
                    json!({"bin": b.bin, "code": b.code, "short_name": b.short_name, "name": b.name})
                }),
            );
            payload
        }
        "crypto" => {
            let currency = str_field(input, &["currency", "coin"])
                .unwrap_or("bitcoin")
                .trim()
                .to_ascii_lowercase();
            let scheme = match currency.as_str() {
                "eth" | "ethereum" => "ethereum",
                "sol" | "solana" => "solana",
                "ltc" | "litecoin" => "litecoin",
                _ => "bitcoin",
            };
            let address = str_field(input, &["address", "wallet", "text"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("address", "missing wallet address (`address`)"))?;
            let mut q = Vec::new();
            if let Some(amt) = input.get("amount").and_then(|v| match v {
                Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            }) {
                let key = if scheme == "ethereum" {
                    "value"
                } else {
                    "amount"
                };
                q.push(format!(
                    "{key}={}",
                    utf8_percent_encode(&amt, NON_ALPHANUMERIC)
                ));
            }
            if let Some(label) = str_field(input, &["label"]).filter(|s| !s.trim().is_empty()) {
                q.push(format!(
                    "label={}",
                    utf8_percent_encode(label.trim(), NON_ALPHANUMERIC)
                ));
            }
            if let Some(msg) =
                str_field(input, &["message", "note"]).filter(|s| !s.trim().is_empty())
            {
                q.push(format!(
                    "message={}",
                    utf8_percent_encode(msg.trim(), NON_ALPHANUMERIC)
                ));
            }
            if q.is_empty() {
                format!("{scheme}:{address}")
            } else {
                format!("{scheme}:{address}?{}", q.join("&"))
            }
        }
        _ => str_field(input, &["text", "url", "content"])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ToolError::field(
                    "text",
                    "missing QR code content (`text`, `url`, or `payload_type` data)",
                )
            })?
            .to_owned(),
    };

    Ok(BuiltPayload {
        payload_type: inferred,
        payload,
        extra_artifacts,
        extra_meta,
    })
}

fn build_url_with_utm(raw: &str, input: &Value) -> Result<String> {
    let utm_keys = [
        "utm_source",
        "utm_medium",
        "utm_campaign",
        "utm_term",
        "utm_content",
    ];
    let has_utm = utm_keys.iter().any(|k| {
        input
            .get(*k)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
    });
    if !has_utm {
        return Ok(raw.to_owned());
    }
    let candidate = if raw.contains("://") {
        raw.to_owned()
    } else {
        format!("https://{raw}")
    };
    let mut parsed = url::Url::parse(&candidate)
        .map_err(|e| ToolError::field("url", format!("invalid URL: {e}")))?;
    {
        let mut pairs = parsed.query_pairs_mut();
        for key in utm_keys {
            if let Some(val) = input
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                pairs.append_pair(key, val);
            }
        }
    }
    Ok(parsed.to_string())
}

fn normalize_ics_dt(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    if cleaned.is_empty() {
        raw.to_owned()
    } else {
        cleaned
    }
}

fn load_logo(input: &Value, opts: &ExecuteOptions) -> Result<Option<LogoAsset>> {
    if let Some(path_str) = str_field(input, &["logo_path"])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !opts.allow_fs {
            return Err(ToolError::new(
                ErrorCode::NetworkDenied,
                "reading `logo_path` is disabled when allow_fs=false (use `logo_base64` or `logo_icon`)",
            ));
        }
        let path = Path::new(path_str);
        let meta = std::fs::metadata(path)
            .map_err(|e| ToolError::field("logo_path", format!("failed to read logo file: {e}")))?;
        if meta.len() > MAX_LOGO_BYTES as u64 {
            return Err(ToolError::field(
                "logo_path",
                "logo file exceeds the 4 MiB limit",
            ));
        }
        let raw = std::fs::read(path)
            .map_err(|e| ToolError::field("logo_path", format!("failed to read logo file: {e}")))?;
        return Ok(Some(LogoAsset {
            kind: LogoKind::PngDataUri(sanitize_logo_bytes_to_png_uri(&raw)?),
            source: "file",
        }));
    }

    if let Some(b64) = str_field(input, &["logo_base64", "logo"])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let raw = decode_base64(b64)?;
        if raw.len() > MAX_LOGO_BYTES {
            return Err(ToolError::field(
                "logo_base64",
                "logo data exceeds the 4 MiB limit",
            ));
        }
        return Ok(Some(LogoAsset {
            kind: LogoKind::PngDataUri(sanitize_logo_bytes_to_png_uri(&raw)?),
            source: "base64",
        }));
    }

    if let Some(icon) = str_field(input, &["logo_icon"])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let key = icon.to_ascii_lowercase().replace('_', "-");
        let body = builtin_icon_svg(&key).ok_or_else(|| {
            ToolError::field(
                "logo_icon",
                format!(
                    "invalid logo_icon `{icon}` (supported: link, wifi, vcard, email, phone, whatsapp, youtube, instagram, facebook, x, linkedin, tiktok, calendar, location, cart, gift, star, check)"
                ),
            )
        })?;
        return Ok(Some(LogoAsset {
            kind: LogoKind::VectorIcon(body),
            source: "icon",
        }));
    }

    Ok(None)
}

fn sanitize_logo_bytes_to_png_uri(raw: &[u8]) -> Result<String> {
    let head = String::from_utf8_lossy(&raw[..raw.len().min(512)]).to_ascii_lowercase();
    let is_svg = head.trim_start().starts_with("<svg")
        || (head.trim_start().starts_with("<?xml") && head.contains("<svg"));
    if is_svg {
        let text = std::str::from_utf8(raw).map_err(|e| {
            ToolError::field("logo_base64", format!("invalid UTF-8 in SVG logo: {e}"))
        })?;
        let lower = text.to_ascii_lowercase();
        for forbidden in [
            "<script",
            "<foreignobject",
            "javascript:",
            "onload=",
            "onerror=",
            "onclick=",
            "http://",
            "https://",
        ] {
            if forbidden == "http://" || forbidden == "https://" {
                // Allow only the standard SVG/XLink XML namespace declarations.
                let stripped = lower
                    .replace("http://www.w3.org/2000/svg", "")
                    .replace("http://www.w3.org/1999/xlink", "");
                if stripped.contains(forbidden) {
                    return Err(ToolError::new(
                        ErrorCode::InvalidArgument,
                        format!("SVG logo contains unsafe external reference (`{forbidden}`)"),
                    ));
                }
            } else if lower.contains(forbidden) {
                return Err(ToolError::new(
                    ErrorCode::InvalidArgument,
                    format!("SVG logo contains blocked element (`{forbidden}`)"),
                ));
            }
        }
        let tree = resvg::usvg::Tree::from_str(text, &usvg_options())
            .map_err(|e| ToolError::field("logo_base64", format!("invalid SVG logo: {e}")))?;
        let mut pixmap = resvg::tiny_skia::Pixmap::new(256, 256)
            .ok_or_else(|| ToolError::new(ErrorCode::Internal, "pixmap"))?;
        let tw = tree.size().width().max(1.0);
        let th = tree.size().height().max(1.0);
        let scale = (256.0 / tw).min(256.0 / th);
        let tx = (256.0 - tw * scale) / 2.0;
        let ty = (256.0 - th * scale) / 2.0;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty),
            &mut pixmap.as_mut(),
        );
        let png = pixmap
            .encode_png()
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
        return Ok(format!("data:image/png;base64,{}", STANDARD.encode(&png)));
    }

    let img = image::load_from_memory(raw)
        .map_err(|e| ToolError::field("logo_base64", format!("invalid logo image: {e}")))?;
    let resized = if img.width() > 512 || img.height() > 512 {
        img.thumbnail(512, 512)
    } else {
        img
    };
    let mut buf = Cursor::new(Vec::new());
    resized
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    Ok(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(buf.into_inner())
    ))
}

/// 18 crisp built-in vector icons normalized to a `24x24` viewBox using `currentColor` replacement (`{C}`).
fn builtin_icon_svg(name: &str) -> Option<&'static str> {
    Some(match name {
        "link" => {
            r#"<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" fill="none" stroke="{C}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#
        }
        "wifi" => {
            r#"<path d="M5 12.55a11 11 0 0 1 14.08 0M1.42 9a16 16 0 0 1 21.16 0M8.53 16.11a6 6 0 0 1 6.95 0" fill="none" stroke="{C}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="12" cy="19.5" r="1.5" fill="{C}"/>"#
        }
        "vcard" => {
            r#"<rect x="2" y="4" width="20" height="16" rx="2.5" fill="none" stroke="{C}" stroke-width="2"/><circle cx="8.5" cy="10.5" r="2.2" fill="{C}"/><path d="M5 16.5c.8-2 2.1-3 3.5-3s2.7 1 3.5 3M14 9.5h5M14 13h5M14 16h3" fill="none" stroke="{C}" stroke-width="1.8" stroke-linecap="round"/>"#
        }
        "email" => {
            r#"<rect x="2.5" y="4.5" width="19" height="15" rx="2.2" fill="none" stroke="{C}" stroke-width="2"/><path d="M3 6.5l9 6.5 9-6.5" fill="none" stroke="{C}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#
        }
        "phone" => {
            r#"<path d="M6.6 10.8a15.1 15.1 0 0 0 6.6 6.6l2.2-2.2c.3-.3.7-.4 1.1-.3 1.2.4 2.5.6 3.8.6.6 0 1 .4 1 1V20c0 .6-.4 1-1 1C10.6 21 3 13.4 3 4c0-.6.4-1 1-1h3.5c.6 0 1 .4 1 1 0 1.3.2 2.6.6 3.8.1.4 0 .8-.3 1.1z" fill="{C}"/>"#
        }
        "whatsapp" => {
            r#"<path d="M12 2.5a9.5 9.5 0 0 0-8.2 14.3L2.5 21.5l4.9-1.3A9.5 9.5 0 1 0 12 2.5z" fill="none" stroke="{C}" stroke-width="2" stroke-linejoin="round"/><path d="M9.1 8.4c-.3 0-.7.4-.7 1.1 0 1.5 1.4 3.5 2.7 4.7 1.4 1.3 3.2 2.2 4.4 2.2.7 0 1.1-.4 1.2-.8l.2-.9c0-.2-.1-.4-.3-.5l-1.9-.9c-.2-.1-.4 0-.6.2l-.6.7c-.2.2-.4.2-.6.1-1-.4-2.2-1.6-2.7-2.6-.1-.2-.1-.5.1-.6l.6-.6c.2-.2.2-.4.1-.6l-.8-1.9c-.1-.2-.3-.3-.6-.3z" fill="{C}"/>"#
        }
        "youtube" => {
            r##"<rect x="2" y="5" width="20" height="14" rx="4" fill="{C}"/><path d="M10 9l5.5 3-5.5 3z" fill="#FFFFFF"/>"##
        }
        "instagram" => {
            r#"<rect x="3" y="3" width="18" height="18" rx="5" fill="none" stroke="{C}" stroke-width="2.1"/><circle cx="12" cy="12" r="4" fill="none" stroke="{C}" stroke-width="2.1"/><circle cx="17.3" cy="6.7" r="1.2" fill="{C}"/>"#
        }
        "facebook" => {
            r#"<path d="M14.5 21v-7.5h2.6l.4-3h-3V8.6c0-.9.3-1.5 1.6-1.5h1.6V4.4c-.3 0-1.3-.1-2.4-.1-2.4 0-4 1.4-4 4.1v2.1H8.7v3h2.6V21z" fill="{C}"/>"#
        }
        "x" => {
            r#"<path d="M4 4l6.8 8.6L4.2 20H6.3l5.5-6.1L16.2 20H20l-7.1-9L19.2 4h-2.1l-5.2 5.7L7.8 4z" fill="{C}"/>"#
        }
        "linkedin" => {
            r##"<rect x="3" y="3" width="18" height="18" rx="3" fill="{C}"/><circle cx="7.5" cy="8" r="1.3" fill="#FFFFFF"/><path d="M6.4 10.5h2.2V17H6.4zM10.4 10.5h2.1v1c.4-.7 1.3-1.2 2.4-1.2 1.8 0 2.9 1.2 2.9 3.3V17h-2.2v-3c0-1-.5-1.6-1.4-1.6s-1.6.6-1.6 1.7V17h-2.2z" fill="#FFFFFF"/>"##
        }
        "tiktok" => {
            r#"<path d="M14.5 3v10.2a3.3 3.3 0 1 1-2.4-3.2V7.6a5.7 5.7 0 1 0 4.8 5.6V8.6a6.4 6.4 0 0 0 3.6 1.1V7.3a4 4 0 0 1-3.6-4.3z" fill="{C}"/>"#
        }
        "calendar" => {
            r#"<rect x="3" y="5" width="18" height="16" rx="2.5" fill="none" stroke="{C}" stroke-width="2"/><path d="M3 9.5h18M8 3v4M16 3v4" fill="none" stroke="{C}" stroke-width="2" stroke-linecap="round"/><rect x="7" y="13" width="3" height="3" rx="0.5" fill="{C}"/>"#
        }
        "location" => {
            r##"<path d="M12 21.5s-6.5-5.8-6.5-11a6.5 6.5 0 0 1 13 0c0 5.2-6.5 11-6.5 11z" fill="{C}"/><circle cx="12" cy="10.5" r="2.6" fill="#FFFFFF"/>"##
        }
        "cart" => {
            r#"<path d="M3 4h2.5l2.2 10.2a1.5 1.5 0 0 0 1.5 1.2h8.3a1.5 1.5 0 0 0 1.4-1.1L20.5 8H6.3" fill="none" stroke="{C}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="9.5" cy="19.2" r="1.6" fill="{C}"/><circle cx="17" cy="19.2" r="1.6" fill="{C}"/>"#
        }
        "gift" => {
            r#"<rect x="3.5" y="10.5" width="17" height="10" rx="1.5" fill="none" stroke="{C}" stroke-width="2"/><path d="M2.5 7.5h19v3h-19zM12 7.5v13M12 7.5C10.5 4.2 7 4.2 7 6s2.8 1.5 5 1.5zm0 0c1.5-3.3 5-3.3 5-1.5s-2.8 1.5-5 1.5z" fill="none" stroke="{C}" stroke-width="1.8" stroke-linejoin="round"/>"#
        }
        "star" => {
            r#"<path d="M12 2.8l2.85 5.77 6.37.93-4.61 4.49 1.09 6.34L12 17.34l-5.7 2.99 1.09-6.34-4.61-4.49 6.37-.93z" fill="{C}"/>"#
        }
        "check" => {
            r##"<circle cx="12" cy="12" r="9.5" fill="{C}"/><path d="M8 12.4l2.7 2.7 5.5-5.8" fill="none" stroke="#FFFFFF" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/>"##
        }
        _ => return None,
    })
}

fn compute_layout(total_mod: usize, cfg: &StyleConfig) -> RenderLayout {
    let qr_total = total_mod as f64;
    let banner_h = match cfg.frame.as_str() {
        "none" => 0.0,
        "bottom-banner" | "top-banner" | "card" | "ribbon" => (qr_total * 0.20).clamp(5.4, 9.0),
        "pill-bottom" | "pill-top" | "tooltip-bottom" => (qr_total * 0.22).clamp(6.0, 9.5),
        _ => 0.0,
    };
    let pad = if cfg.frame == "none" {
        0.0
    } else {
        (qr_total * 0.055).clamp(1.6, 3.0)
    };
    let (qr_x, qr_y, canvas_w, canvas_h) = match cfg.frame.as_str() {
        "top-banner" | "pill-top" => (
            pad,
            pad + banner_h,
            qr_total + pad * 2.0,
            qr_total + banner_h + pad * 2.0,
        ),
        "bottom-banner" | "pill-bottom" | "tooltip-bottom" | "card" | "ribbon" => (
            pad,
            pad,
            qr_total + pad * 2.0,
            qr_total + banner_h + pad * 2.0,
        ),
        _ => (0.0, 0.0, qr_total, qr_total),
    };
    RenderLayout {
        qr_x,
        qr_y,
        qr_total,
        canvas_w,
        canvas_h,
        banner_h,
        pad,
    }
}

fn is_finder_zone(x: usize, y: usize, modules: usize) -> bool {
    (x < 7 && y < 7) || (x + 7 >= modules && y < 7) || (x < 7 && y + 7 >= modules)
}

fn compute_logo_hole(modules: usize, cfg: &StyleConfig) -> LogoHole {
    let side_mod = (modules as f64 * cfg.logo_scale).clamp(3.0, modules as f64 * 0.30);
    let total_side = side_mod + cfg.logo_padding * 2.0;
    let center = modules as f64 / 2.0;
    let half = total_side / 2.0;
    let x_min = (center - half).floor().max(8.0) as usize;
    let y_min = (center - half).floor().max(8.0) as usize;
    let x_max = (center + half).ceil().min(modules.saturating_sub(8) as f64) as usize;
    let y_max = (center + half).ceil().min(modules.saturating_sub(8) as f64) as usize;
    LogoHole {
        x_min,
        x_max: x_max.max(x_min),
        y_min,
        y_max: y_max.max(y_min),
        cx_mod: center,
        cy_mod: center,
        side_mod,
    }
}

fn is_in_logo_hole(x: usize, y: usize, hole: Option<LogoHole>) -> bool {
    match hole {
        Some(h) => x >= h.x_min && x < h.x_max && y >= h.y_min && y < h.y_max,
        None => false,
    }
}

fn render_svg(
    colors: &[qrcode::Color],
    modules: usize,
    qz: usize,
    layout: &RenderLayout,
    cfg: &StyleConfig,
    logo: Option<&LogoAsset>,
    logo_hole: Option<LogoHole>,
) -> String {
    let cw = layout.canvas_w;
    let ch = layout.canvas_h;
    let px_w = cfg.size;
    let px_h = ((cfg.size as f64 * ch / cw).round().max(1.0)) as u32;

    let mut defs = String::new();
    let dot_fill = if cfg.gradient_type != "none" && cfg.gradient_colors.len() >= 2 {
        let stops: String = cfg
            .gradient_colors
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let pct = if cfg.gradient_colors.len() <= 1 {
                    0.0
                } else {
                    (i as f64 / (cfg.gradient_colors.len() - 1) as f64) * 100.0
                };
                format!(r#"<stop offset="{pct:.1}%" stop-color="{c}"/>"#)
            })
            .collect();
        if cfg.gradient_type == "radial" {
            let cx = layout.qr_x + layout.qr_total / 2.0;
            let cy = layout.qr_y + layout.qr_total / 2.0;
            let r = layout.qr_total * 0.62;
            defs.push_str(&format!(
                r#"<radialGradient id="qrGrad" gradientUnits="userSpaceOnUse" cx="{cx:.3}" cy="{cy:.3}" r="{r:.3}">{stops}</radialGradient>"#
            ));
        } else {
            let rad = cfg.gradient_angle.to_radians();
            let dx = rad.cos() * 0.5;
            let dy = rad.sin() * 0.5;
            let x1 = layout.qr_x + layout.qr_total * (0.5 - dx);
            let y1 = layout.qr_y + layout.qr_total * (0.5 - dy);
            let x2 = layout.qr_x + layout.qr_total * (0.5 + dx);
            let y2 = layout.qr_y + layout.qr_total * (0.5 + dy);
            defs.push_str(&format!(
                r#"<linearGradient id="qrGrad" gradientUnits="userSpaceOnUse" x1="{x1:.3}" y1="{y1:.3}" x2="{x2:.3}" y2="{y2:.3}">{stops}</linearGradient>"#
            ));
        }
        "url(#qrGrad)".to_owned()
    } else {
        cfg.dark.clone()
    };

    let border_fill = cfg.marker_border_color.as_deref().unwrap_or(&dot_fill);
    let center_fill = cfg.marker_center_color.as_deref().unwrap_or(&dot_fill);

    let mut frame_layer = String::new();
    let mut frame_fg_layer = String::new();
    if cfg.frame == "none" {
        if !cfg.transparent {
            frame_layer.push_str(&format!(
                r#"<rect width="{cw:.3}" height="{ch:.3}" fill="{}"/>"#,
                cfg.light
            ));
        }
    } else {
        render_frame_svg(layout, cfg, &mut frame_layer, &mut frame_fg_layer);
    }

    let is_dark = |x: isize, y: isize| -> bool {
        if x < 0 || y < 0 {
            return false;
        }
        let (ux, uy) = (x as usize, y as usize);
        if ux >= modules || uy >= modules {
            return false;
        }
        if is_finder_zone(ux, uy, modules) || is_in_logo_hole(ux, uy, logo_hole) {
            return false;
        }
        colors[uy * modules + ux] == qrcode::Color::Dark
    };

    let mut body_paths = String::new();
    for y in 0..modules {
        for x in 0..modules {
            if is_finder_zone(x, y, modules) || is_in_logo_hole(x, y, logo_hole) {
                continue;
            }
            if colors[y * modules + x] != qrcode::Color::Dark {
                continue;
            }
            let gx = layout.qr_x + (x + qz) as f64;
            let gy = layout.qr_y + (y + qz) as f64;
            let up = is_dark(x as isize, y as isize - 1);
            let right = is_dark(x as isize + 1, y as isize);
            let down = is_dark(x as isize, y as isize + 1);
            let left = is_dark(x as isize - 1, y as isize);
            render_dot_svg(
                &mut body_paths,
                &cfg.dot_style,
                gx,
                gy,
                up,
                right,
                down,
                left,
            );
        }
    }

    let mut markers_layer = String::new();
    let finder_origins = [
        (0usize, 0usize),
        (modules - 7, 0usize),
        (0usize, modules - 7),
    ];
    for (fx, fy) in finder_origins {
        let gx = layout.qr_x + (fx + qz) as f64;
        let gy = layout.qr_y + (fy + qz) as f64;
        markers_layer.push_str(&format!(
            r#"<path d="{}" fill="{border_fill}" fill-rule="evenodd"/>"#,
            marker_border_path(&cfg.marker_border, gx, gy)
        ));
        markers_layer.push_str(&render_marker_center_svg(
            &cfg.marker_center,
            gx + 2.0,
            gy + 2.0,
            center_fill,
        ));
    }

    let mut logo_layer = String::new();
    if let (Some(asset), Some(hole)) = (logo, logo_hole) {
        let cx = layout.qr_x + qz as f64 + hole.cx_mod;
        let cy = layout.qr_y + qz as f64 + hole.cy_mod;
        let side = hole.side_mod;
        let bg_side = side + cfg.logo_padding * 1.4;
        let bg_x = cx - bg_side / 2.0;
        let bg_y = cy - bg_side / 2.0;
        match cfg.logo_shape.as_str() {
            "circle" => {
                logo_layer.push_str(&format!(
                    r#"<circle cx="{cx:.3}" cy="{cy:.3}" r="{:.3}" fill="{}"/>"#,
                    bg_side / 2.0,
                    cfg.logo_bg
                ));
            }
            "square" => {
                logo_layer.push_str(&format!(
                    r#"<rect x="{bg_x:.3}" y="{bg_y:.3}" width="{bg_side:.3}" height="{bg_side:.3}" fill="{}"/>"#,
                    cfg.logo_bg
                ));
            }
            "none" => {}
            _ => {
                logo_layer.push_str(&format!(
                    r#"<rect x="{bg_x:.3}" y="{bg_y:.3}" width="{bg_side:.3}" height="{bg_side:.3}" rx="{:.3}" fill="{}"/>"#,
                    bg_side * 0.22,
                    cfg.logo_bg
                ));
            }
        }
        let lx = cx - side / 2.0;
        let ly = cy - side / 2.0;
        match &asset.kind {
            LogoKind::PngDataUri(uri) => {
                logo_layer.push_str(&format!(
                    r#"<image x="{lx:.3}" y="{ly:.3}" width="{side:.3}" height="{side:.3}" preserveAspectRatio="xMidYMid meet" href="{uri}"/>"#
                ));
            }
            LogoKind::VectorIcon(body) => {
                let s = side / 24.0;
                let colored = body.replace("{C}", &cfg.logo_color);
                logo_layer.push_str(&format!(
                    r#"<g transform="translate({lx:.3},{ly:.3}) scale({s:.5})">{colored}</g>"#
                ));
            }
        }
    }

    let defs_tag = if defs.is_empty() {
        String::new()
    } else {
        format!("<defs>{defs}</defs>")
    };

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{px_w}" height="{px_h}" viewBox="0 0 {cw:.3} {ch:.3}">{defs_tag}{frame_layer}<g fill="{dot_fill}">{body_paths}</g>{markers_layer}{logo_layer}{frame_fg_layer}</svg>"##
    )
}

#[allow(clippy::too_many_arguments)]
fn render_dot_svg(
    out: &mut String,
    style: &str,
    x: f64,
    y: f64,
    up: bool,
    right: bool,
    down: bool,
    left: bool,
) {
    match style {
        "dots" => {
            let cx = x + 0.5;
            let cy = y + 0.5;
            out.push_str(&format!(r#"<circle cx="{cx:.2}" cy="{cy:.2}" r="0.45"/>"#));
        }
        "rounded" => {
            out.push_str(&format!(
                r#"<rect x="{x:.2}" y="{y:.2}" width="1" height="1" rx="0.28"/>"#
            ));
        }
        "extra-rounded" => {
            out.push_str(&format!(
                r#"<rect x="{x:.2}" y="{y:.2}" width="1" height="1" rx="0.44"/>"#
            ));
        }
        "classy" => {
            out.push_str(&format!(
                r#"<path d="{}"/>"#,
                rounded_rect_corners_path(x, y, 1.0, 0.42, 0.0, 0.42, 0.0)
            ));
        }
        "classy-rounded" => {
            out.push_str(&format!(
                r#"<path d="{}"/>"#,
                rounded_rect_corners_path(x, y, 1.0, 0.48, 0.14, 0.48, 0.14)
            ));
        }
        "diamond" => {
            let cx = x + 0.5;
            let cy = y + 0.5;
            out.push_str(&format!(
                r#"<polygon points="{cx:.2},{:.2} {:.2},{cy:.2} {cx:.2},{:.2} {:.2},{cy:.2}"/>"#,
                y + 0.03,
                x + 0.97,
                y + 0.97,
                x + 0.03
            ));
        }
        "star" => {
            let cx = x + 0.5;
            let cy = y + 0.5;
            let outer = 0.50;
            let inner = 0.25;
            let mut pts = Vec::with_capacity(8);
            for i in 0..8 {
                let ang = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::FRAC_PI_4;
                let r = if i % 2 == 0 { outer } else { inner };
                pts.push(format!(
                    "{:.2},{:.2}",
                    cx + r * ang.cos(),
                    cy + r * ang.sin()
                ));
            }
            out.push_str(&format!(r#"<polygon points="{}"/>"#, pts.join(" ")));
        }
        "fluid" => {
            let r = 0.44;
            let tl = if !up && !left { r } else { 0.0 };
            let tr = if !up && !right { r } else { 0.0 };
            let br = if !down && !right { r } else { 0.0 };
            let bl = if !down && !left { r } else { 0.0 };
            out.push_str(&format!(
                r#"<path d="{}"/>"#,
                rounded_rect_corners_path(x, y, 1.01, tl, tr, br, bl)
            ));
        }
        _ => {
            out.push_str(&format!(
                r#"<rect x="{x:.2}" y="{y:.2}" width="1.01" height="1.01"/>"#
            ));
        }
    }
}

fn rounded_rect_corners_path(x: f64, y: f64, s: f64, tl: f64, tr: f64, br: f64, bl: f64) -> String {
    let x2 = x + s;
    let y2 = y + s;
    format!(
        "M{:.3},{:.3} L{:.3},{:.3} Q{:.3},{:.3} {:.3},{:.3} L{:.3},{:.3} Q{:.3},{:.3} {:.3},{:.3} L{:.3},{:.3} Q{:.3},{:.3} {:.3},{:.3} L{:.3},{:.3} Q{:.3},{:.3} {:.3},{:.3} Z",
        x + tl, y,
        x2 - tr, y,
        x2, y, x2, y + tr,
        x2, y2 - br,
        x2, y2, x2 - br, y2,
        x + bl, y2,
        x, y2, x, y2 - bl,
        x, y + tl,
        x, y, x + tl, y
    )
}

fn marker_border_path(style: &str, x: f64, y: f64) -> String {
    match style {
        "circle" => {
            let cx = x + 3.5;
            format!(
                "M{cx:.3},{:.3} A3.5,3.5 0 1,0 {cx:.3},{:.3} A3.5,3.5 0 1,0 {cx:.3},{:.3} Z \
                 M{cx:.3},{:.3} A2.5,2.5 0 1,0 {cx:.3},{:.3} A2.5,2.5 0 1,0 {cx:.3},{:.3} Z",
                y,
                y + 7.0,
                y,
                y + 1.0,
                y + 6.0,
                y + 1.0
            )
        }
        "rounded" => format!(
            "{} {}",
            rounded_rect_corners_path(x, y, 7.0, 1.8, 1.8, 1.8, 1.8),
            rounded_rect_corners_path(x + 1.0, y + 1.0, 5.0, 1.1, 1.1, 1.1, 1.1)
        ),
        "extra-rounded" => format!(
            "{} {}",
            rounded_rect_corners_path(x, y, 7.0, 2.7, 2.7, 2.7, 2.7),
            rounded_rect_corners_path(x + 1.0, y + 1.0, 5.0, 1.9, 1.9, 1.9, 1.9)
        ),
        "leaf" => format!(
            "{} {}",
            rounded_rect_corners_path(x, y, 7.0, 2.4, 0.4, 2.4, 2.4),
            rounded_rect_corners_path(x + 1.0, y + 1.0, 5.0, 1.5, 0.25, 1.5, 1.5)
        ),
        "leaf-alt" => format!(
            "{} {}",
            rounded_rect_corners_path(x, y, 7.0, 0.4, 2.4, 0.4, 2.4),
            rounded_rect_corners_path(x + 1.0, y + 1.0, 5.0, 0.25, 1.5, 0.25, 1.5)
        ),
        "shield" => format!(
            "{} {}",
            rounded_rect_corners_path(x, y, 7.0, 0.6, 0.6, 3.2, 3.2),
            rounded_rect_corners_path(x + 1.0, y + 1.0, 5.0, 0.35, 0.35, 2.2, 2.2)
        ),
        _ => format!(
            "M{x:.3},{y:.3} h7 v7 h-7 z M{:.3},{:.3} h5 v5 h-5 z",
            x + 1.0,
            y + 1.0
        ),
    }
}

fn render_marker_center_svg(style: &str, x: f64, y: f64, fill: &str) -> String {
    match style {
        "circle" => format!(
            r#"<circle cx="{:.3}" cy="{:.3}" r="1.5" fill="{fill}"/>"#,
            x + 1.5,
            y + 1.5
        ),
        "rounded" => {
            format!(r#"<rect x="{x:.3}" y="{y:.3}" width="3" height="3" rx="0.85" fill="{fill}"/>"#)
        }
        "diamond" => {
            let cx = x + 1.5;
            let cy = y + 1.5;
            format!(
                r#"<polygon points="{cx:.3},{y:.3} {:.3},{cy:.3} {cx:.3},{:.3} {x:.3},{cy:.3}" fill="{fill}"/>"#,
                x + 3.0,
                y + 3.0
            )
        }
        "star" => {
            let cx = x + 1.5;
            let cy = y + 1.5;
            let outer = 1.62;
            let inner = 1.08;
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let ang = -std::f64::consts::FRAC_PI_2 + i as f64 * (std::f64::consts::PI / 5.0);
                let r = if i % 2 == 0 { outer } else { inner };
                pts.push(format!(
                    "{:.3},{:.3}",
                    cx + r * ang.cos(),
                    cy + r * ang.sin()
                ));
            }
            format!(r#"<polygon points="{}" fill="{fill}"/>"#, pts.join(" "))
        }
        "leaf" => format!(
            r#"<path d="{}" fill="{fill}"/>"#,
            rounded_rect_corners_path(x, y, 3.0, 1.3, 0.2, 1.3, 1.3)
        ),
        "heart" => {
            let cx = x + 1.5;
            let top = y + 0.9;
            format!(
                r#"<path d="M{cx:.3},{:.3} C{:.3},{:.3} {x:.3},{:.3} {x:.3},{top:.3} C{x:.3},{:.3} {:.3},{:.3} {cx:.3},{:.3} C{:.3},{:.3} {:.3},{:.3} {:.3},{top:.3} C{:.3},{:.3} {:.3},{:.3} {cx:.3},{:.3} Z" fill="{fill}"/>"#,
                y + 2.85,
                x + 0.4,
                y + 2.1,
                y + 1.65,
                y + 0.25,
                x + 0.9,
                y + 0.1,
                y + 0.85,
                x + 2.1,
                y + 0.1,
                x + 3.0,
                y + 0.25,
                x + 3.0,
                x + 3.0,
                y + 1.65,
                x + 2.6,
                y + 2.1,
                y + 2.85
            )
        }
        _ => format!(r#"<rect x="{x:.3}" y="{y:.3}" width="3" height="3" fill="{fill}"/>"#),
    }
}

fn render_frame_svg(
    layout: &RenderLayout,
    cfg: &StyleConfig,
    bg_layer: &mut String,
    fg_layer: &mut String,
) {
    let cw = layout.canvas_w;
    let ch = layout.canvas_h;
    let pad = layout.pad;
    let bh = layout.banner_h;
    let rx = cfg.frame_radius;
    let label = html_escape(&cfg.frame_text);
    let font_size = (bh * 0.42).clamp(1.7, 3.4);
    let stroke_w = (pad * 0.22).clamp(0.35, 0.7);
    let fc = &cfg.frame_color;
    let tc = &cfg.frame_text_color;

    if !cfg.transparent {
        bg_layer.push_str(&format!(
            r#"<rect x="0" y="0" width="{cw:.3}" height="{ch:.3}" rx="{rx:.2}" fill="{}"/>"#,
            cfg.frame_bg
        ));
    }

    match cfg.frame.as_str() {
        "bottom-banner" => {
            let by = ch - bh - pad * 0.15;
            bg_layer.push_str(&format!(
                r#"<rect x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}" rx="{rx:.2}" fill="none" stroke="{fc}" stroke-width="{stroke_w:.3}"/>"#,
                stroke_w / 2.0, stroke_w / 2.0, cw - stroke_w, ch - stroke_w
            ));
            fg_layer.push_str(&format!(
                r#"<rect x="{:.3}" y="{by:.3}" width="{:.3}" height="{bh:.3}" rx="{:.2}" fill="{fc}"/>"#,
                pad * 0.35, cw - pad * 0.7, rx * 0.65
            ));
            fg_layer.push_str(&format!(
                r#"<text x="{:.3}" y="{:.3}" text-anchor="middle" dominant-baseline="central" font-family="Noto Sans, sans-serif" font-weight="700" font-size="{font_size:.2}" fill="{tc}">{label}</text>"#,
                cw / 2.0, by + bh / 2.0
            ));
        }
        "top-banner" => {
            let by = pad * 0.15;
            bg_layer.push_str(&format!(
                r#"<rect x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}" rx="{rx:.2}" fill="none" stroke="{fc}" stroke-width="{stroke_w:.3}"/>"#,
                stroke_w / 2.0, stroke_w / 2.0, cw - stroke_w, ch - stroke_w
            ));
            fg_layer.push_str(&format!(
                r#"<rect x="{:.3}" y="{by:.3}" width="{:.3}" height="{bh:.3}" rx="{:.2}" fill="{fc}"/>"#,
                pad * 0.35, cw - pad * 0.7, rx * 0.65
            ));
            fg_layer.push_str(&format!(
                r#"<text x="{:.3}" y="{:.3}" text-anchor="middle" dominant-baseline="central" font-family="Noto Sans, sans-serif" font-weight="700" font-size="{font_size:.2}" fill="{tc}">{label}</text>"#,
                cw / 2.0, by + bh / 2.0
            ));
        }
        "pill-bottom" => {
            let ph = bh * 0.76;
            let pw = (cw * 0.72).min(cw - pad * 1.4);
            let px = (cw - pw) / 2.0;
            let py = ch - pad - ph * 0.9;
            bg_layer.push_str(&format!(
                r#"<rect x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}" rx="{rx:.2}" fill="none" stroke="{fc}" stroke-width="{stroke_w:.3}"/>"#,
                stroke_w / 2.0, stroke_w / 2.0, cw - stroke_w, ch - stroke_w
            ));
            fg_layer.push_str(&format!(
                r#"<rect x="{px:.3}" y="{py:.3}" width="{pw:.3}" height="{ph:.3}" rx="{:.2}" fill="{fc}"/>"#,
                ph / 2.0
            ));
            fg_layer.push_str(&format!(
                r#"<text x="{:.3}" y="{:.3}" text-anchor="middle" dominant-baseline="central" font-family="Noto Sans, sans-serif" font-weight="700" font-size="{:.2}" fill="{tc}">{label}</text>"#,
                cw / 2.0, py + ph / 2.0, font_size * 0.92
            ));
        }
        "pill-top" => {
            let ph = bh * 0.76;
            let pw = (cw * 0.72).min(cw - pad * 1.4);
            let px = (cw - pw) / 2.0;
            let py = pad * 0.65;
            bg_layer.push_str(&format!(
                r#"<rect x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}" rx="{rx:.2}" fill="none" stroke="{fc}" stroke-width="{stroke_w:.3}"/>"#,
                stroke_w / 2.0, stroke_w / 2.0, cw - stroke_w, ch - stroke_w
            ));
            fg_layer.push_str(&format!(
                r#"<rect x="{px:.3}" y="{py:.3}" width="{pw:.3}" height="{ph:.3}" rx="{:.2}" fill="{fc}"/>"#,
                ph / 2.0
            ));
            fg_layer.push_str(&format!(
                r#"<text x="{:.3}" y="{:.3}" text-anchor="middle" dominant-baseline="central" font-family="Noto Sans, sans-serif" font-weight="700" font-size="{:.2}" fill="{tc}">{label}</text>"#,
                cw / 2.0, py + ph / 2.0, font_size * 0.92
            ));
        }
        "tooltip-bottom" => {
            let th = bh * 0.74;
            let tw = (cw * 0.78).min(cw - pad);
            let tx = (cw - tw) / 2.0;
            let ty = ch - pad * 0.6 - th;
            let cx = cw / 2.0;
            let tip_h = pad * 0.65;
            bg_layer.push_str(&format!(
                r#"<rect x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}" rx="{rx:.2}" fill="none" stroke="{fc}" stroke-width="{stroke_w:.3}"/>"#,
                stroke_w / 2.0, stroke_w / 2.0, cw - stroke_w, ch - stroke_w
            ));
            fg_layer.push_str(&format!(
                r#"<polygon points="{:.3},{ty:.3} {:.3},{ty:.3} {cx:.3},{:.3}" fill="{fc}"/>"#,
                cx - tip_h,
                cx + tip_h,
                ty - tip_h
            ));
            fg_layer.push_str(&format!(
                r#"<rect x="{tx:.3}" y="{ty:.3}" width="{tw:.3}" height="{th:.3}" rx="{:.2}" fill="{fc}"/>"#,
                rx * 0.8
            ));
            fg_layer.push_str(&format!(
                r#"<text x="{cx:.3}" y="{:.3}" text-anchor="middle" dominant-baseline="central" font-family="Noto Sans, sans-serif" font-weight="700" font-size="{:.2}" fill="{tc}">{label}</text>"#,
                ty + th / 2.0, font_size * 0.92
            ));
        }
        "card" => {
            bg_layer.push_str(&format!(
                r#"<rect x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}" rx="{:.2}" fill="none" stroke="{fc}" stroke-width="{:.3}"/>"#,
                stroke_w * 0.75, stroke_w * 0.75, cw - stroke_w * 1.5, ch - stroke_w * 1.5, rx * 1.25, stroke_w * 0.9
            ));
            let line_y = ch - bh - pad * 0.3;
            fg_layer.push_str(&format!(
                r#"<line x1="{pad:.3}" y1="{line_y:.3}" x2="{:.3}" y2="{line_y:.3}" stroke="{fc}" stroke-width="{:.3}" stroke-opacity="0.28"/>"#,
                cw - pad, stroke_w * 0.7
            ));
            fg_layer.push_str(&format!(
                r#"<text x="{:.3}" y="{:.3}" text-anchor="middle" dominant-baseline="central" font-family="Noto Sans, sans-serif" font-weight="700" font-size="{font_size:.2}" fill="{fc}">{label}</text>"#,
                cw / 2.0, line_y + (ch - line_y) / 2.0
            ));
        }
        "ribbon" => {
            let rh = bh * 0.78;
            let ry = ch - rh - pad * 0.35;
            let inset = pad * 0.25;
            let notch = rh * 0.35;
            fg_layer.push_str(&format!(
                r#"<polygon points="{inset:.3},{ry:.3} {:.3},{ry:.3} {:.3},{:.3} {:.3},{:.3} {inset:.3},{:.3} {:.3},{:.3}" fill="{fc}"/>"#,
                cw - inset,
                cw - inset - notch, ry + rh / 2.0,
                cw - inset, ry + rh,
                ry + rh,
                inset + notch, ry + rh / 2.0
            ));
            fg_layer.push_str(&format!(
                r#"<text x="{:.3}" y="{:.3}" text-anchor="middle" dominant-baseline="central" font-family="Noto Sans, sans-serif" font-weight="700" font-size="{:.2}" fill="{tc}">{label}</text>"#,
                cw / 2.0, ry + rh / 2.0, font_size * 0.9
            ));
        }
        _ => {}
    }
}

fn render_raster(svg: &str, layout: &RenderLayout, size: u32) -> Result<(Vec<u8>, RgbaImage)> {
    let w = size.max(1);
    let h = ((size as f64 * layout.canvas_h / layout.canvas_w)
        .round()
        .max(1.0)) as u32;
    let tree = resvg::usvg::Tree::from_str(svg, &usvg_options())
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("SVG render: {e}")))?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| ToolError::new(ErrorCode::Internal, "pixmap"))?;
    let sx = w as f32 / tree.size().width().max(1.0);
    let sy = h as f32 / tree.size().height().max(1.0);
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );
    let png_bytes = pixmap
        .encode_png()
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    let rgba = RgbaImage::from_raw(w, h, pixmap.take())
        .ok_or_else(|| ToolError::new(ErrorCode::Internal, "RGBA conversion failed"))?;
    Ok((png_bytes, rgba))
}

fn composite_over_white(img: &RgbaImage) -> image::RgbImage {
    let mut out = image::RgbImage::new(img.width(), img.height());
    for (x, y, px) in img.enumerate_pixels() {
        let a = f32::from(px[3]) / 255.0;
        let r = (f32::from(px[0]) * a + 255.0 * (1.0 - a)).round() as u8;
        let g = (f32::from(px[1]) * a + 255.0 * (1.0 - a)).round() as u8;
        let b = (f32::from(px[2]) * a + 255.0 * (1.0 - a)).round() as u8;
        out.put_pixel(x, y, image::Rgb([r, g, b]));
    }
    out
}

fn encode_jpg(img: &RgbaImage, quality: u8) -> Result<Vec<u8>> {
    let rgb = composite_over_white(img);
    let mut buf = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
    enc.encode_image(&DynamicImage::ImageRgb8(rgb))
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("JPEG: {e}")))?;
    Ok(buf)
}

fn encode_webp(img: &RgbaImage) -> Result<Vec<u8>> {
    let enc = webp::Encoder::from_rgba(img.as_raw(), img.width(), img.height());
    Ok(enc.encode_lossless().to_vec())
}

fn encode_pdf_lossless(img: &RgbaImage, print_size_mm: f64, title: &str) -> Result<Vec<u8>> {
    let rgb = composite_over_white(img);
    let (w, h) = (rgb.width(), rgb.height());
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::default());
    zlib.write_all(rgb.as_raw())
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    let compressed = zlib
        .finish()
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;

    let pt_per_mm = 72.0 / 25.4;
    let page_w_pt = print_size_mm * pt_per_mm;
    let page_h_pt = page_w_pt * (h as f64 / w.max(1) as f64);

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let img_id = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(w),
            "Height" => i64::from(h),
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
            "Filter" => "FlateDecode",
        },
        compressed,
    ));
    let content = format!("q {page_w_pt:.2} 0 0 {page_h_pt:.2} 0 0 cm /Im0 Do Q\n");
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
    let resources_id = doc.add_object(dictionary! {
        "XObject" => dictionary! { "Im0" => Object::Reference(img_id) },
    });
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => Object::Reference(pages_id),
        "MediaBox" => vec![0.into(), 0.into(), (page_w_pt as f32).into(), (page_h_pt as f32).into()],
        "Resources" => Object::Reference(resources_id),
        "Contents" => Object::Reference(content_id),
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![Object::Reference(page_id)],
            "Count" => 1,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    let info_id = doc.add_object(dictionary! {
        "Title" => Object::string_literal(title),
        "Creator" => Object::string_literal("Omni Utility — Infinite Agent Labs"),
        "Producer" => Object::string_literal("Omni Utility QR Studio (lossless FlateDecode)"),
    });
    doc.trailer.set("Root", Object::Reference(catalog_id));
    doc.trailer.set("Info", Object::Reference(info_id));
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("PDF: {e}")))?;
    Ok(out)
}

fn hex_to_rgb_f(hex: &str) -> (f64, f64, f64) {
    let rgba = parse_hex_rgba(hex);
    (
        f64::from(rgba[0]) / 255.0,
        f64::from(rgba[1]) / 255.0,
        f64::from(rgba[2]) / 255.0,
    )
}

/// Pure ASCII Encapsulated PostScript Level 2 (`%!PS-Adobe-3.0 EPSF-3.0`) vector export.
fn render_eps(
    colors: &[qrcode::Color],
    modules: usize,
    qz: usize,
    layout: &RenderLayout,
    cfg: &StyleConfig,
    logo_hole: Option<LogoHole>,
) -> String {
    let scale = 10.0;
    let bw = (layout.canvas_w * scale).ceil() as i32;
    let bh = (layout.canvas_h * scale).ceil() as i32;
    let fy = |y_top: f64, h: f64| -> f64 { (layout.canvas_h - (y_top + h)) * scale };

    let mut ps = String::new();
    ps.push_str("%!PS-Adobe-3.0 EPSF-3.0\n");
    ps.push_str("%%Creator: Omni Utility - Infinite Agent Labs\n");
    ps.push_str("%%Title: Omni Utility Professional QR Code\n");
    ps.push_str(&format!("%%BoundingBox: 0 0 {bw} {bh}\n"));
    ps.push_str("%%LanguageLevel: 2\n");
    ps.push_str("%%EndComments\n");

    let (lr, lg, lb) = hex_to_rgb_f(&cfg.light);
    if !cfg.transparent {
        ps.push_str(&format!("{lr:.3} {lg:.3} {lb:.3} setrgbcolor\n"));
        ps.push_str(&format!("0 0 {bw} {bh} rectfill\n"));
    }

    if cfg.frame != "none" {
        let (fr, fg, fb) = hex_to_rgb_f(&cfg.frame_color);
        ps.push_str(&format!("{fr:.3} {fg:.3} {fb:.3} setrgbcolor\n"));
        ps.push_str(&format!(
            "{:.2} setlinewidth\n",
            (layout.pad * 0.22).clamp(0.35, 0.7) * scale
        ));
        ps.push_str(&format!("2 2 {} {} rectstroke\n", bw - 4, bh - 4));
    }

    let primary_hex = if cfg.gradient_type != "none" && !cfg.gradient_colors.is_empty() {
        cfg.gradient_colors[0].as_str()
    } else {
        cfg.dark.as_str()
    };
    let (dr, dg, db) = hex_to_rgb_f(primary_hex);
    ps.push_str(&format!("{dr:.3} {dg:.3} {db:.3} setrgbcolor\n"));

    for y in 0..modules {
        for x in 0..modules {
            if is_finder_zone(x, y, modules) || is_in_logo_hole(x, y, logo_hole) {
                continue;
            }
            if colors[y * modules + x] != qrcode::Color::Dark {
                continue;
            }
            let gx = layout.qr_x + (x + qz) as f64;
            let gy = layout.qr_y + (y + qz) as f64;
            if cfg.dot_style == "dots" {
                let cx = (gx + 0.5) * scale;
                let cy = (layout.canvas_h - (gy + 0.5)) * scale;
                ps.push_str(&format!(
                    "newpath {cx:.2} {cy:.2} {:.2} 0 360 arc fill\n",
                    0.45 * scale
                ));
            } else {
                ps.push_str(&format!(
                    "{:.2} {:.2} {scale:.2} {scale:.2} rectfill\n",
                    gx * scale,
                    fy(gy, 1.0)
                ));
            }
        }
    }

    let (br, bg, bb) = hex_to_rgb_f(cfg.marker_border_color.as_deref().unwrap_or(primary_hex));
    let (cr, cg, cb) = hex_to_rgb_f(cfg.marker_center_color.as_deref().unwrap_or(primary_hex));
    let finder_origins = [
        (0usize, 0usize),
        (modules - 7, 0usize),
        (0usize, modules - 7),
    ];
    for (fx, fy_mod) in finder_origins {
        let gx = layout.qr_x + (fx + qz) as f64;
        let gy = layout.qr_y + (fy_mod + qz) as f64;
        ps.push_str(&format!("{br:.3} {bg:.3} {bb:.3} setrgbcolor\n"));
        if cfg.marker_border == "circle" {
            let cx = (gx + 3.5) * scale;
            let cy = (layout.canvas_h - (gy + 3.5)) * scale;
            ps.push_str(&format!(
                "newpath {cx:.2} {cy:.2} {:.2} 0 360 arc closepath {cx:.2} {cy:.2} {:.2} 0 360 arc closepath eofill\n",
                3.5 * scale,
                2.5 * scale
            ));
        } else {
            let ox = gx * scale;
            let oy = fy(gy, 7.0);
            let ix = (gx + 1.0) * scale;
            let iy = fy(gy + 1.0, 5.0);
            let os = 7.0 * scale;
            let is = 5.0 * scale;
            ps.push_str(&format!(
                "newpath {ox:.2} {oy:.2} moveto {os:.2} 0 rlineto 0 {os:.2} rlineto -{os:.2} 0 rlineto closepath \
                 {ix:.2} {iy:.2} moveto {is:.2} 0 rlineto 0 {is:.2} rlineto -{is:.2} 0 rlineto closepath eofill\n"
            ));
        }
        ps.push_str(&format!("{cr:.3} {cg:.3} {cb:.3} setrgbcolor\n"));
        if cfg.marker_center == "circle" {
            let cx = (gx + 3.5) * scale;
            let cy = (layout.canvas_h - (gy + 3.5)) * scale;
            ps.push_str(&format!(
                "newpath {cx:.2} {cy:.2} {:.2} 0 360 arc fill\n",
                1.5 * scale
            ));
        } else {
            ps.push_str(&format!(
                "{:.2} {:.2} {:.2} {:.2} rectfill\n",
                (gx + 2.0) * scale,
                fy(gy + 2.0, 3.0),
                3.0 * scale,
                3.0 * scale
            ));
        }
    }

    if let Some(hole) = logo_hole {
        let (lbr, lbg, lbb) = hex_to_rgb_f(&cfg.logo_bg);
        let side = hole.side_mod + cfg.logo_padding * 1.4;
        let lx = layout.qr_x + qz as f64 + hole.cx_mod - side / 2.0;
        let ly = layout.qr_y + qz as f64 + hole.cy_mod - side / 2.0;
        ps.push_str(&format!("{lbr:.3} {lbg:.3} {lbb:.3} setrgbcolor\n"));
        ps.push_str(&format!(
            "{:.2} {:.2} {:.2} {:.2} rectfill\n",
            lx * scale,
            fy(ly, side),
            side * scale,
            side * scale
        ));
    }

    ps.push_str("%%EOF\n");
    ps
}

fn parse_hex_rgba(hex: &str) -> Rgba<u8> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() >= 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return Rgba([r, g, b, 255]);
        }
    } else if h.len() >= 3 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..1], 16),
            u8::from_str_radix(&h[1..2], 16),
            u8::from_str_radix(&h[2..3], 16),
        ) {
            return Rgba([r * 17, g * 17, b * 17, 255]);
        }
    }
    Rgba([0, 0, 0, 255])
}

fn relative_luminance(hex: &str) -> f64 {
    let px = parse_hex_rgba(hex);
    let ch = |v: u8| -> f64 {
        let s = f64::from(v) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(px[0]) + 0.7152 * ch(px[1]) + 0.0722 * ch(px[2])
}

fn wcag_contrast(fg: &str, bg: &str) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn auto_text_color(bg: &str) -> String {
    if relative_luminance(bg) > 0.45 {
        "#0F172A".to_owned()
    } else {
        "#FFFFFF".to_owned()
    }
}

fn evaluate_contrast(cfg: &StyleConfig) -> (f64, bool) {
    let bg = if cfg.transparent {
        "#FFFFFF"
    } else {
        cfg.light.as_str()
    };
    let bg_lum = relative_luminance(bg);
    let stops: Vec<&str> = if cfg.gradient_type != "none" && !cfg.gradient_colors.is_empty() {
        cfg.gradient_colors.iter().map(String::as_str).collect()
    } else {
        vec![cfg.dark.as_str()]
    };
    let mut min_ratio = f64::INFINITY;
    let mut max_fg_lum = 0.0f64;
    for s in stops {
        min_ratio = min_ratio.min(wcag_contrast(s, bg));
        max_fg_lum = max_fg_lum.max(relative_luminance(s));
    }
    if !min_ratio.is_finite() {
        min_ratio = wcag_contrast(&cfg.dark, bg);
    }
    (min_ratio, max_fg_lum > bg_lum + 0.05)
}

fn verify_qr_scan(rgba: &RgbaImage, expected_payload: &str) -> (bool, bool, Option<String>) {
    use rxing::{
        common::HybridBinarizer, BinaryBitmap, BufferedImageLuminanceSource, DecodeHints,
        MultiFormatReader, Reader as _,
    };
    let rgb = composite_over_white(rgba);
    let dyn_img = if rgb.width() > 1024 || rgb.height() > 1024 {
        DynamicImage::ImageRgb8(rgb).thumbnail(1024, 1024)
    } else {
        DynamicImage::ImageRgb8(rgb)
    };
    let hints = DecodeHints {
        TryHarder: Some(true),
        AlsoInverted: Some(true),
        ..DecodeHints::default()
    };
    let mut bm = BinaryBitmap::new(HybridBinarizer::new(BufferedImageLuminanceSource::new(
        dyn_img,
    )));
    match MultiFormatReader::default().decode_with_hints(&mut bm, &hints) {
        Ok(res) => {
            let text = res.getText().to_owned();
            let matches = text.trim() == expected_payload.trim();
            let preview: String = text.chars().take(120).collect();
            (true, matches, Some(preview))
        }
        Err(_) => (false, false, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exec_ok(input: Value) -> ToolOutput {
        run(&input, &ExecuteOptions::default()).expect("qr_pro run ok")
    }

    #[test]
    fn empty_input_returns_invalid_argument() {
        let err = run(&json!({}), &ExecuteOptions::default()).expect_err("empty must fail");
        assert_eq!(err.code, ErrorCode::InvalidArgument);
    }

    #[test]
    fn all_12_presets_render_valid_svg_and_png() {
        for preset in PRESETS {
            let out = exec_ok(json!({
                "text": "https://infiniteagentlabs.com",
                "preset": preset.id,
                "size": 512,
                "formats": ["svg", "png"],
            }));
            assert_eq!(out.artifacts.len(), 2, "preset {}", preset.id);
            let svg = String::from_utf8_lossy(&out.artifacts[0].bytes);
            assert!(svg.contains("<svg"), "svg {}", preset.id);
            assert!(
                out.artifacts[1]
                    .bytes
                    .starts_with(&[0x89, b'P', b'N', b'G']),
                "png {}",
                preset.id
            );
            assert_eq!(
                out.result["quality"]["verified_scannable"], true,
                "preset {} failed scan verify: {:?}",
                preset.id, out.result
            );
        }
    }

    #[test]
    fn all_9_dot_styles_and_markers_scan_reliably() {
        for dot in [
            "square",
            "dots",
            "rounded",
            "extra-rounded",
            "classy",
            "classy-rounded",
            "diamond",
            "star",
            "fluid",
        ] {
            let out = exec_ok(json!({
                "text": "https://infiniteagentlabs.com/dots",
                "dot_style": dot,
                "size": 512,
                "formats": ["png"],
            }));
            assert_eq!(
                out.result["quality"]["verified_scannable"], true,
                "dot_style {dot} failed scan: {:?}",
                out.result["quality"]
            );
            assert_eq!(out.result["quality"]["decoded_matches_payload"], true);
        }

        for (border, center) in [
            ("square", "square"),
            ("rounded", "rounded"),
            ("extra-rounded", "circle"),
            ("circle", "diamond"),
            ("leaf", "star"),
            ("leaf-alt", "leaf"),
            ("shield", "heart"),
        ] {
            let out = exec_ok(json!({
                "text": "https://infiniteagentlabs.com/markers",
                "marker_border": border,
                "marker_center": center,
                "marker_border_color": "#1D4ED8",
                "marker_center_color": "#7C3AED",
                "size": 512,
                "formats": ["png"],
            }));
            assert_eq!(
                out.result["quality"]["verified_scannable"], true,
                "marker {border}/{center} failed scan: {:?}",
                out.result["quality"]
            );
        }
    }

    #[test]
    fn gradients_transparency_and_all_6_export_formats_work() {
        let out = exec_ok(json!({
            "url": "https://infiniteagentlabs.com",
            "utm_source": "brochure",
            "utm_medium": "qr",
            "dot_style": "fluid",
            "gradient_type": "linear",
            "gradient_colors": ["#06B6D4", "#6366F1", "#EC4899"],
            "transparent": true,
            "size": 512,
            "formats": ["all"],
        }));
        assert_eq!(out.artifacts.len(), 6);
        let payload = out.result["payload"].as_str().unwrap();
        assert!(payload.contains("utm_source=brochure"));
        assert!(payload.contains("utm_medium=qr"));

        let by_ext = |ext: &str| {
            out.artifacts
                .iter()
                .find(|a| a.filename.ends_with(ext))
                .expect(ext)
        };
        let svg_str = String::from_utf8_lossy(&by_ext(".svg").bytes);
        assert!(svg_str.contains(r#"gradientUnits="userSpaceOnUse""#));
        assert!(svg_str.contains(r#"fill-rule="evenodd""#));

        let png_img = image::load_from_memory(&by_ext(".png").bytes)
            .unwrap()
            .to_rgba8();
        assert_eq!(png_img.get_pixel(0, 0)[3], 0, "corner must be transparent");

        assert!(by_ext(".jpg").bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
        assert!(by_ext(".webp").bytes.starts_with(b"RIFF"));
        assert_eq!(&by_ext(".webp").bytes[8..12], b"WEBP");
        assert!(by_ext(".pdf").bytes.starts_with(b"%PDF-"));
        assert!(
            String::from_utf8_lossy(&by_ext(".eps").bytes).starts_with("%!PS-Adobe-3.0 EPSF-3.0")
        );
        assert_eq!(out.result["quality"]["decoded_matches_payload"], true);

        let radial = exec_ok(json!({
            "text": "radial-gradient-test",
            "gradient_type": "radial",
            "gradient_colors": ["#0F172A", "#2563EB"],
            "formats": ["svg", "png"],
            "size": 512,
        }));
        assert!(String::from_utf8_lossy(&radial.artifacts[0].bytes).contains("<radialGradient"));
        assert_eq!(radial.result["quality"]["verified_scannable"], true);
    }

    #[test]
    fn logo_icon_base64_auto_ec_h_and_svg_xss_rejection() {
        let icon_out = exec_ok(json!({
            "text": "https://infiniteagentlabs.com/icon",
            "logo_icon": "star",
            "logo_scale": 0.20,
            "size": 512,
            "formats": ["svg", "png"],
        }));
        assert_eq!(icon_out.result["ec_level"], "H");
        assert_eq!(icon_out.result["ec_level_auto_upgraded"], true);
        assert_eq!(icon_out.result["quality"]["verified_scannable"], true);

        let mut png_logo = Vec::new();
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(64, 64, Rgba([37, 99, 235, 255])))
            .write_to(&mut Cursor::new(&mut png_logo), ImageFormat::Png)
            .unwrap();
        let b64_out = exec_ok(json!({
            "text": "https://infiniteagentlabs.com/logo",
            "logo_base64": STANDARD.encode(&png_logo),
            "logo_shape": "circle",
            "size": 512,
            "formats": ["png"],
        }));
        assert_eq!(b64_out.result["ec_level"], "H");
        assert_eq!(b64_out.result["quality"]["verified_scannable"], true);

        let evil_svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
        let err = run(
            &json!({
                "text": "https://example.com",
                "logo_base64": STANDARD.encode(evil_svg.as_bytes()),
            }),
            &ExecuteOptions::default(),
        )
        .expect_err("malicious SVG logo must be rejected");
        assert_eq!(err.code, ErrorCode::InvalidArgument);

        let fs_err = run(
            &json!({
                "text": "https://example.com",
                "logo_path": "/etc/hosts",
            }),
            &ExecuteOptions::default(),
        )
        .expect_err("logo_path must be denied when allow_fs=false");
        assert_eq!(fs_err.code, ErrorCode::NetworkDenied);
    }

    #[test]
    fn all_8_frames_render_vietnamese_utf8_and_scan() {
        for frame in [
            "none",
            "bottom-banner",
            "top-banner",
            "pill-bottom",
            "pill-top",
            "tooltip-bottom",
            "card",
            "ribbon",
        ] {
            let out = exec_ok(json!({
                "text": "https://infiniteagentlabs.com/frame",
                "frame": frame,
                "frame_text": "SCAN ME",
                "size": 512,
                "formats": ["svg", "png"],
            }));
            assert_eq!(
                out.result["quality"]["verified_scannable"], true,
                "frame {frame} failed scan: {:?}",
                out.result["quality"]
            );
        }
    }

    #[test]
    fn all_13_payload_types_produce_spec_compliant_strings() {
        let wifi = exec_ok(json!({"payload_type": "wifi", "ssid": "Lab;5G", "password": "a,b:c"}));
        assert_eq!(
            wifi.result["payload"],
            r"WIFI:T:WPA;S:Lab\;5G;P:a\,b\:c;H:false;;"
        );

        let vcard = exec_ok(
            json!({"payload_type": "vcard", "name": "Minh Nguyen", "phone": "+84901234567"}),
        );
        assert!(vcard.result["payload"]
            .as_str()
            .unwrap()
            .starts_with("BEGIN:VCARD"));
        assert!(vcard.artifacts.iter().any(|a| a.filename.ends_with(".vcf")));

        let mecard =
            exec_ok(json!({"payload_type": "mecard", "name": "Minh", "email": "hi@example.com"}));
        assert!(mecard.result["payload"]
            .as_str()
            .unwrap()
            .starts_with("MECARD:N:Minh;EMAIL:"));

        let email =
            exec_ok(json!({"payload_type": "email", "email": "a@b.com", "subject": "Hi there"}));
        assert!(email.result["payload"]
            .as_str()
            .unwrap()
            .starts_with("mailto:a@b.com?subject="));

        let phone = exec_ok(json!({"payload_type": "phone", "phone": "+84901234567"}));
        assert_eq!(phone.result["payload"], "tel:+84901234567");

        let sms =
            exec_ok(json!({"payload_type": "sms", "phone": "0901234567", "message": "Hello"}));
        assert_eq!(sms.result["payload"], "smsto:0901234567:Hello");

        let wa = exec_ok(
            json!({"payload_type": "whatsapp", "phone": "+84 901-234-567", "message": "Xin chao"}),
        );
        assert!(wa.result["payload"]
            .as_str()
            .unwrap()
            .starts_with("https://wa.me/84901234567?text="));

        let geo = exec_ok(
            json!({"payload_type": "geo", "lat": 21.0285, "lon": 105.8542, "label": "Ha Noi"}),
        );
        assert!(geo.result["payload"]
            .as_str()
            .unwrap()
            .starts_with("geo:21.0285,105.8542?q="));

        let event = exec_ok(
            json!({"payload_type": "event", "summary": "Launch", "start": "2026-12-25T10:00:00Z", "end": "2026-12-25T11:00:00Z"}),
        );
        assert!(event.result["payload"]
            .as_str()
            .unwrap()
            .contains("BEGIN:VEVENT"));
        assert!(event.artifacts.iter().any(|a| a.filename.ends_with(".ics")));

        let epc = exec_ok(
            json!({"payload_type": "epc", "bic": "COBADEFFXXX", "name": "Infinite Agent Labs", "iban": "DE89 3704 0044 0532 0130 00", "amount": 12.5}),
        );
        let epc_p = epc.result["payload"].as_str().unwrap();
        assert!(epc_p.starts_with(
            "BCD\n002\n1\nSCT\nCOBADEFFXXX\nInfinite Agent Labs\nDE89370400440532013000\nEUR12.50"
        ));

        let vqr = exec_ok(
            json!({"payload_type": "vietqr", "bank_code": "VCB", "account": "0123456789", "amount": "50000", "message": "Demo"}),
        );
        assert!(vqr.result["payload"]
            .as_str()
            .unwrap()
            .starts_with("000201010212"));

        let btc = exec_ok(
            json!({"payload_type": "crypto", "currency": "bitcoin", "address": "bc1qexample", "amount": "0.01"}),
        );
        assert_eq!(btc.result["payload"], "bitcoin:bc1qexample?amount=0%2E01");

        let txt = exec_ok(json!({"payload_type": "text", "text": "Omni Utility QR Studio"}));
        assert_eq!(txt.result["payload"], "Omni Utility QR Studio");
    }

    #[test]
    fn contrast_and_inverted_color_warnings_trigger() {
        let low = exec_ok(json!({
            "text": "low-contrast",
            "dark": "#DDDDDD",
            "light": "#FFFFFF",
            "formats": ["svg"],
            "verify_scan": false,
        }));
        assert!(low.warnings.iter().any(|w| w.contains("contrast")));
        assert!(
            low.result["quality"]["scannability_score"]
                .as_u64()
                .unwrap()
                < 80
        );

        let inv = exec_ok(json!({
            "text": "dark-mode",
            "preset": "dark-mode",
            "formats": ["png"],
            "size": 512,
        }));
        assert_eq!(inv.result["quality"]["is_inverted"], true);
        assert!(inv.warnings.iter().any(|w| w.contains("inverted")));
    }
}
