//! CSS generators (gradient, box-shadow, text-shadow, border-radius, glassmorphism,
//! neumorphism, neo-brutalism, grain noise, button), string/URL-safe CSS formatter & minifier,
//! and sandboxed HTML/CSS playground.

use super::color::{hsl_to_rgb, luminance, mix, parse_color, parse_color_str, rgb_to_hsl, Rgb};
use crate::common::*;
use omni_utility_core::{Artifact, Result, ToolError, ToolOutput};
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

static RE_STYLE_CLOSE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)</style").expect("regex"));

fn f64_opt(input: &Value, keys: &[&str]) -> Option<f64> {
    for k in keys {
        if let Some(v) = input.get(*k) {
            if let Some(f) = v.as_f64() {
                return Some(f);
            }
            if let Some(s) = v.as_str() {
                if let Ok(f) = s.trim().replace(',', ".").parse::<f64>() {
                    return Some(f);
                }
            }
        }
    }
    None
}

fn color_with_optional_alpha(c: Rgb, explicit_opacity: Option<f64>) -> String {
    if let Some(op) = explicit_opacity {
        c.rgba_css(Some(op))
    } else if c.has_alpha {
        c.hex()
    } else {
        c.rgba_css(None)
    }
}

pub fn run_css_tool(slug: &str, input: &Value) -> Result<ToolOutput> {
    let c = parse_color(input, &["color", "background"])?;
    let c2 = parse_color(input, &["color2", "to"]).unwrap_or_else(|_| {
        mix(
            c,
            Rgb {
                r: 255,
                g: 255,
                b: 255,
                a: 1.0,
                has_alpha: false,
            },
            0.4,
        )
    });
    let radius = f64_opt(input, &["radius"]).unwrap_or(12.0).max(0.0);

    match slug {
        "css-gradient-generator" => {
            let kind = str_field(input, &["type", "kind"])
                .unwrap_or("linear")
                .trim()
                .to_ascii_lowercase();
            let angle = f64_opt(input, &["angle"]).unwrap_or(135.0);
            let shape = str_field(input, &["shape"]).unwrap_or("ellipse");
            let cx = f64_opt(input, &["x"]).unwrap_or(50.0);
            let cy = f64_opt(input, &["y"]).unwrap_or(50.0);
            let repeating = bool_or(input, "repeating", false);

            let mut stops: Vec<(String, f64)> = Vec::new();
            if let Some(arr) = input.get("stops").and_then(Value::as_array) {
                let len = arr.len().max(1);
                for (i, item) in arr.iter().take(8).enumerate() {
                    if let Some(s) = item.as_str() {
                        let col = parse_color_str(s, "stops")?;
                        let pos = if len == 1 {
                            0.0
                        } else {
                            i as f64 * 100.0 / (len - 1) as f64
                        };
                        stops.push((col.hex(), pos));
                    } else if let Some(obj) = item.as_object() {
                        let col_s = obj
                            .get("color")
                            .and_then(Value::as_str)
                            .unwrap_or("#0f766e");
                        let col = parse_color_str(col_s, "stops")?;
                        let pos =
                            obj.get("position")
                                .and_then(Value::as_f64)
                                .unwrap_or_else(|| {
                                    if len == 1 {
                                        0.0
                                    } else {
                                        i as f64 * 100.0 / (len - 1) as f64
                                    }
                                });
                        stops.push((col.hex(), pos));
                    }
                }
            }
            if stops.len() < 2 {
                stops = vec![(c.hex(), 0.0), (c2.hex(), 100.0)];
                if let Ok(c3) = parse_color(input, &["color3"]) {
                    stops = vec![(c.hex(), 0.0), (c3.hex(), 50.0), (c2.hex(), 100.0)];
                }
            }
            let stops_str = stops
                .iter()
                .map(|(col, pos)| format!("{col} {:.1}%", pos))
                .collect::<Vec<_>>()
                .join(", ");
            let prefix = if repeating { "repeating-" } else { "" };
            let grad = match kind.as_str() {
                "radial" => format!("{prefix}radial-gradient({shape} at {cx}% {cy}%, {stops_str})"),
                "conic" => {
                    format!("{prefix}conic-gradient(from {angle}deg at {cx}% {cy}%, {stops_str})")
                }
                _ => format!("{prefix}linear-gradient({angle}deg, {stops_str})"),
            };
            let css = format!(
                ".gradient {{\n  background-color: {};\n  background: {grad};\n}}",
                c.hex6()
            );
            let mut artifacts = Vec::new();
            if bool_or(input, "export_png", false) || bool_or(input, "png", false) {
                let w = u64_or(input, "width", 512).clamp(16, 2048) as u32;
                let h = u64_or(input, "height", 512).clamp(16, 2048) as u32;
                let stop_tags = stops
                    .iter()
                    .map(|(col, pos)| format!(r#"<stop offset="{pos:.1}%" stop-color="{col}"/>"#))
                    .collect::<Vec<_>>()
                    .join("");
                let grad_def = if kind == "radial" {
                    format!(
                        r#"<radialGradient id="g" cx="{cx}%" cy="{cy}%" r="70%">{stop_tags}</radialGradient>"#
                    )
                } else {
                    let rad = (angle - 90.0).to_radians();
                    let x1 = 50.0 - 50.0 * rad.cos();
                    let y1 = 50.0 - 50.0 * rad.sin();
                    let x2 = 50.0 + 50.0 * rad.cos();
                    let y2 = 50.0 + 50.0 * rad.sin();
                    format!(
                        r#"<linearGradient id="g" x1="{x1:.1}%" y1="{y1:.1}%" x2="{x2:.1}%" y2="{y2:.1}%">{stop_tags}</linearGradient>"#
                    )
                };
                let svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><defs>{grad_def}</defs><rect width="{w}" height="{h}" fill="url(#g)"/></svg>"#
                );
                if let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &usvg_options()) {
                    if let Some(mut pix) = resvg::tiny_skia::Pixmap::new(w, h) {
                        resvg::render(
                            &tree,
                            resvg::tiny_skia::Transform::identity(),
                            &mut pix.as_mut(),
                        );
                        if let Ok(png) = pix.encode_png() {
                            artifacts.push(Artifact::new("gradient.png", "image/png", png));
                        }
                    }
                }
            }
            Ok(ToolOutput {
                result: json!({
                    "type": kind,
                    "repeating": repeating,
                    "angle": angle,
                    "stops": stops.iter().map(|(col, p)| json!({"color": col, "position": p})).collect::<Vec<_>>(),
                    "gradient": grad,
                    "css": css
                }),
                artifacts,
                warnings: Vec::new(),
            })
        }
        "css-box-shadow-generator" => {
            let mut layers_desc = Vec::new();
            let mut parts = Vec::new();
            if let Some(arr) = input.get("layers").and_then(Value::as_array) {
                for l in arr.iter().take(8) {
                    let x = f64_opt(l, &["x"]).unwrap_or(0.0);
                    let y = f64_opt(l, &["y"]).unwrap_or(10.0);
                    let blur = f64_opt(l, &["blur"]).unwrap_or(24.0).max(0.0);
                    let spread = f64_opt(l, &["spread"]).unwrap_or(0.0);
                    let inset = bool_or(l, "inset", false);
                    let col = parse_color(l, &["color"]).unwrap_or(c);
                    let op = f64_opt(l, &["opacity"]);
                    let col_css = color_with_optional_alpha(col, op);
                    let pfx = if inset { "inset " } else { "" };
                    parts.push(format!("{pfx}{x}px {y}px {blur}px {spread}px {col_css}"));
                    layers_desc.push(json!({"x": x, "y": y, "blur": blur, "spread": spread, "inset": inset, "color": col_css}));
                }
            }
            if parts.is_empty() {
                let preset = str_field(input, &["preset"]).unwrap_or("");
                let (dx, dy, db, ds) = match preset {
                    "hard" => (4.0, 4.0, 0.0, 0.0),
                    "elevated" => (0.0, 20.0, 40.0, -8.0),
                    "soft" => (0.0, 8.0, 24.0, -4.0),
                    _ => (0.0, 10.0, 30.0, -10.0),
                };
                let x = f64_opt(input, &["x"]).unwrap_or(dx);
                let y = f64_opt(input, &["y"]).unwrap_or(dy);
                let blur = f64_opt(input, &["blur"]).unwrap_or(db).max(0.0);
                let spread = f64_opt(input, &["spread"]).unwrap_or(ds);
                let inset = bool_or(input, "inset", false);
                let op = f64_opt(input, &["opacity"]);
                let col_css = if op.is_some() || c.has_alpha {
                    color_with_optional_alpha(c, op)
                } else {
                    c.rgba_css(Some(0.35))
                };
                let pfx = if inset { "inset " } else { "" };
                parts.push(format!("{pfx}{x}px {y}px {blur}px {spread}px {col_css}"));
                layers_desc.push(json!({"x": x, "y": y, "blur": blur, "spread": spread, "inset": inset, "color": col_css}));
            }
            let val = parts.join(", ");
            let css = format!(".shadow {{\n  box-shadow: {val};\n}}");
            Ok(ToolOutput::json(
                json!({"box_shadow": val, "layers": layers_desc, "css": css}),
            ))
        }
        "css-text-shadow-generator" => {
            let preset = str_field(input, &["preset"]).unwrap_or("");
            let mut parts = Vec::new();
            let mut layers_desc = Vec::new();
            if let Some(arr) = input.get("layers").and_then(Value::as_array) {
                for l in arr.iter().take(8) {
                    let x = f64_opt(l, &["x"]).unwrap_or(2.0);
                    let y = f64_opt(l, &["y"]).unwrap_or(4.0);
                    let blur = f64_opt(l, &["blur"]).unwrap_or(8.0).max(0.0);
                    let col = parse_color(l, &["color"]).unwrap_or(c);
                    let op = f64_opt(l, &["opacity"]);
                    let col_css = color_with_optional_alpha(col, op);
                    parts.push(format!("{x}px {y}px {blur}px {col_css}"));
                    layers_desc.push(json!({"x": x, "y": y, "blur": blur, "color": col_css}));
                }
            }
            if parts.is_empty() && preset == "neon" {
                for b in [4.0, 10.0, 24.0, 42.0] {
                    parts.push(format!("0px 0px {b}px {}", c.hex6()));
                    layers_desc.push(json!({"x": 0.0, "y": 0.0, "blur": b, "color": c.hex6()}));
                }
            } else if parts.is_empty() {
                let x = f64_opt(input, &["x"]).unwrap_or(2.0);
                let y = f64_opt(input, &["y"]).unwrap_or(4.0);
                let blur = f64_opt(input, &["blur"]).unwrap_or(8.0).max(0.0);
                let op = f64_opt(input, &["opacity"]);
                let col_css = if op.is_some() || c.has_alpha {
                    color_with_optional_alpha(c, op)
                } else {
                    c.rgba_css(Some(0.45))
                };
                parts.push(format!("{x}px {y}px {blur}px {col_css}"));
                layers_desc.push(json!({"x": x, "y": y, "blur": blur, "color": col_css}));
            }
            let val = parts.join(", ");
            let css = format!(".text-shadow {{\n  text-shadow: {val};\n}}");
            Ok(ToolOutput::json(
                json!({"text_shadow": val, "layers": layers_desc, "css": css}),
            ))
        }
        "css-border-radius-generator" => {
            let mode = str_field(input, &["mode"]).unwrap_or("simple");
            let unit = str_field(input, &["unit"]).unwrap_or("px");
            let val = if mode == "organic" || mode == "blob" || input.get("h1").is_some() {
                let h1 = f64_opt(input, &["h1"]).unwrap_or(30.0);
                let h2 = f64_opt(input, &["h2"]).unwrap_or(70.0);
                let h3 = f64_opt(input, &["h3"]).unwrap_or(70.0);
                let h4 = f64_opt(input, &["h4"]).unwrap_or(30.0);
                let v1 = f64_opt(input, &["v1"]).unwrap_or(30.0);
                let v2 = f64_opt(input, &["v2"]).unwrap_or(30.0);
                let v3 = f64_opt(input, &["v3"]).unwrap_or(70.0);
                let v4 = f64_opt(input, &["v4"]).unwrap_or(70.0);
                format!("{h1}% {h2}% {h3}% {h4}% / {v1}% {v2}% {v3}% {v4}%")
            } else {
                let tl = f64_opt(input, &["tl", "top_left"]).unwrap_or(radius);
                let tr = f64_opt(input, &["tr", "top_right"]).unwrap_or(radius);
                let br = f64_opt(input, &["br", "bottom_right"]).unwrap_or(radius);
                let bl = f64_opt(input, &["bl", "bottom_left"]).unwrap_or(radius);
                if (tl - tr).abs() < 1e-6 && (tr - br).abs() < 1e-6 && (br - bl).abs() < 1e-6 {
                    format!("{tl}{unit}")
                } else if (tl - br).abs() < 1e-6 && (tr - bl).abs() < 1e-6 {
                    format!("{tl}{unit} {tr}{unit}")
                } else {
                    format!("{tl}{unit} {tr}{unit} {br}{unit} {bl}{unit}")
                }
            };
            let css = format!(".rounded {{\n  border-radius: {val};\n}}");
            Ok(ToolOutput::json(
                json!({"border_radius": val, "mode": mode, "css": css}),
            ))
        }
        "css-glassmorphism-generator" => {
            let glass_col = parse_color(input, &["color", "background"]).unwrap_or(Rgb {
                r: 255,
                g: 255,
                b: 255,
                a: 1.0,
                has_alpha: false,
            });
            let opacity = f64_opt(input, &["opacity"]).unwrap_or(0.22).clamp(0.0, 1.0);
            let blur = f64_opt(input, &["blur"]).unwrap_or(16.0).max(0.0);
            let saturate = f64_opt(input, &["saturate"]).unwrap_or(150.0).max(0.0);
            let border_opacity = f64_opt(input, &["border_opacity"])
                .unwrap_or(0.35)
                .clamp(0.0, 1.0);
            let border_width = f64_opt(input, &["border_width"]).unwrap_or(1.0).max(0.0);
            let bg = glass_col.rgba_css(Some(opacity));
            let bdr = Rgb {
                r: 255,
                g: 255,
                b: 255,
                a: border_opacity,
                has_alpha: true,
            }
            .rgba_css(None);
            let css = format!(
                ".glass {{\n  background: {bg};\n  -webkit-backdrop-filter: blur({blur}px) saturate({saturate}%);\n  backdrop-filter: blur({blur}px) saturate({saturate}%);\n  border: {border_width}px solid {bdr};\n  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.15);\n  border-radius: {radius}px;\n}}"
            );
            Ok(ToolOutput::json(json!({
                "blur": blur,
                "opacity": opacity,
                "saturate": saturate,
                "border_opacity": border_opacity,
                "css": css
            })))
        }
        "css-neumorphism-generator" => {
            let base = parse_color(input, &["color", "background"]).unwrap_or(Rgb {
                r: 224,
                g: 229,
                b: 236,
                a: 1.0,
                has_alpha: false,
            });
            let shape = str_field(input, &["shape"]).unwrap_or("flat");
            let dist = f64_opt(input, &["distance"]).unwrap_or(10.0).max(1.0);
            let blur = f64_opt(input, &["blur"]).unwrap_or(dist * 2.0).max(0.0);
            let intensity = f64_opt(input, &["intensity"])
                .unwrap_or(0.15)
                .clamp(0.01, 0.6);
            let (h, s, l) = rgb_to_hsl(base);
            let (dr, dg, db) = hsl_to_rgb(h, s, (l - intensity).clamp(0.0, 1.0));
            let (lr, lg, lb) = hsl_to_rgb(h, s, (l + intensity).clamp(0.0, 1.0));
            let dark_hex = Rgb {
                r: dr,
                g: dg,
                b: db,
                a: 1.0,
                has_alpha: false,
            }
            .hex6();
            let light_hex = Rgb {
                r: lr,
                g: lg,
                b: lb,
                a: 1.0,
                has_alpha: false,
            }
            .hex6();
            let bg_css = match shape {
                "concave" => format!("linear-gradient(145deg, {dark_hex}, {light_hex})"),
                "convex" => format!("linear-gradient(145deg, {light_hex}, {dark_hex})"),
                _ => base.hex6(),
            };
            let inset = if shape == "pressed" { "inset " } else { "" };
            let shadow = format!("{inset}{dist}px {dist}px {blur}px {dark_hex}, {inset}-{dist}px -{dist}px {blur}px {light_hex}");
            let css = format!(".neumorph {{\n  background: {bg_css};\n  border-radius: {radius}px;\n  box-shadow: {shadow};\n}}");
            Ok(ToolOutput::json(json!({
                "shape": shape,
                "dark_shadow": dark_hex,
                "light_shadow": light_hex,
                "css": css
            })))
        }
        "css-neobrutalism-generator" => {
            let bg = parse_color(input, &["color", "background"]).unwrap_or(Rgb {
                r: 255,
                g: 222,
                b: 89,
                a: 1.0,
                has_alpha: false,
            });
            let border_col = parse_color(input, &["border_color"]).unwrap_or(Rgb {
                r: 0,
                g: 0,
                b: 0,
                a: 1.0,
                has_alpha: false,
            });
            let shadow_col = parse_color(input, &["shadow_color"]).unwrap_or(border_col);
            let bw = f64_opt(input, &["border_width"]).unwrap_or(3.0).max(0.0);
            let ox = f64_opt(input, &["offset_x", "shadow_x"]).unwrap_or(6.0);
            let oy = f64_opt(input, &["offset_y", "shadow_y"]).unwrap_or(6.0);
            let r = f64_opt(input, &["radius"]).unwrap_or(0.0).max(0.0);
            let css = format!(
                ".brutal {{\n  background: {};\n  border: {bw}px solid {};\n  box-shadow: {ox}px {oy}px 0 {};\n  border-radius: {r}px;\n  font-weight: 800;\n  transition: transform .12s ease, box-shadow .12s ease;\n}}\n.brutal:hover {{\n  transform: translate(2px, 2px);\n  box-shadow: {}px {}px 0 {};\n}}\n.brutal:active {{\n  transform: translate({ox}px, {oy}px);\n  box-shadow: 0 0 0 {};\n}}",
                bg.hex(),
                border_col.hex(),
                shadow_col.hex(),
                (ox - 2.0).max(0.0),
                (oy - 2.0).max(0.0),
                shadow_col.hex(),
                shadow_col.hex()
            );
            Ok(ToolOutput::json(
                json!({"css": css, "background": bg.hex(), "border_color": border_col.hex(), "shadow_color": shadow_col.hex()}),
            ))
        }
        "grain-background-generator" => {
            let freq = f64_opt(input, &["frequency", "base_frequency"])
                .unwrap_or(0.75)
                .clamp(0.01, 2.0);
            let octaves = u64_or(input, "octaves", 3).clamp(1, 8);
            let opacity = f64_opt(input, &["opacity"]).unwrap_or(0.18).clamp(0.0, 1.0);
            let size = u64_or(input, "size", 160).clamp(32, 1024);
            let seed = u64_or(input, "seed", 1);
            let mono = bool_or(input, "monochrome", true);
            let sat_filter = if mono {
                "<feColorMatrix type='saturate' values='0'/>"
            } else {
                ""
            };
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='{size}' height='{size}'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='{freq}' numOctaves='{octaves}' seed='{seed}' stitchTiles='stitch'/>{sat_filter}</filter><rect width='100%' height='100%' filter='url(#n)' opacity='{opacity}'/></svg>"
            );
            let encoded = svg
                .replace('%', "%25")
                .replace('<', "%3C")
                .replace('>', "%3E")
                .replace('#', "%23");
            let css = format!(
                ".noise {{\n  background-color: {};\n  background-image: url(\"data:image/svg+xml,{encoded}\");\n}}",
                c.hex()
            );
            Ok(ToolOutput {
                result: json!({"css": css, "svg": svg, "frequency": freq, "octaves": octaves, "opacity": opacity, "monochrome": mono}),
                artifacts: vec![Artifact::new(
                    "noise.svg",
                    "image/svg+xml",
                    svg.into_bytes(),
                )],
                warnings: Vec::new(),
            })
        }
        _ => {
            let label = str_field(input, &["text", "label"]).unwrap_or("Button");
            let fg = parse_color(input, &["text_color", "foreground"]).unwrap_or_else(|_| {
                if luminance(c) > 0.45 {
                    Rgb {
                        r: 17,
                        g: 24,
                        b: 39,
                        a: 1.0,
                        has_alpha: false,
                    }
                } else {
                    Rgb {
                        r: 255,
                        g: 255,
                        b: 255,
                        a: 1.0,
                        has_alpha: false,
                    }
                }
            });
            let pad_x = f64_opt(input, &["pad_x", "padX"]).unwrap_or(20.0).max(0.0);
            let pad_y = f64_opt(input, &["pad_y", "padY"]).unwrap_or(12.0).max(0.0);
            let font_size = f64_opt(input, &["font_size", "fontSize"])
                .unwrap_or(16.0)
                .max(8.0);
            let font_weight = u64_or(input, "font_weight", u64_or(input, "fontWeight", 700));
            let bw = f64_opt(input, &["border_width", "borderWidth"])
                .unwrap_or(0.0)
                .max(0.0);
            let bcol = parse_color(input, &["border_color", "borderColor"]).unwrap_or(c);
            let shadow_on = bool_or(input, "shadow", true);
            let uppercase = bool_or(input, "uppercase", false);
            let darken = f64_opt(input, &["hover_darken", "hoverDarken"])
                .unwrap_or(0.12)
                .clamp(0.0, 0.5);
            let hover_bg = mix(
                c,
                Rgb {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 1.0,
                    has_alpha: false,
                },
                darken,
            );
            let shadow_line = if shadow_on {
                format!(
                    "\n  box-shadow: 0 8px 20px -8px {};",
                    c.rgba_css(Some(0.55))
                )
            } else {
                String::new()
            };
            let upper_line = if uppercase {
                "\n  text-transform: uppercase;"
            } else {
                ""
            };
            let border_line = if bw > 0.0 {
                format!("\n  border: {bw}px solid {};", bcol.hex())
            } else {
                "\n  border: none;".to_owned()
            };
            let css = format!(
                ".button {{\n  background: {};\n  color: {};\n  border-radius: {radius}px;\n  padding: {pad_y}px {pad_x}px;\n  font-size: {font_size}px;\n  font-weight: {font_weight};{border_line}{shadow_line}{upper_line}\n  cursor: pointer;\n  transition: background-color .15s ease, transform .15s ease, box-shadow .15s ease;\n}}\n.button:hover {{\n  background: {};\n  transform: translateY(-2px);\n}}\n.button:active {{ transform: translateY(0); }}\n.button:focus-visible {{\n  outline: 3px solid {};\n  outline-offset: 2px;\n}}",
                c.hex(),
                fg.hex(),
                hover_bg.hex(),
                c.rgba_css(Some(0.45))
            );
            let html = format!(r#"<button class="button">{}</button>"#, html_escape(label));
            Ok(ToolOutput::json(
                json!({"css": css, "html": html, "hover_color": hover_bg.hex()}),
            ))
        }
    }
}

#[derive(Clone, Debug)]
enum CssTok {
    Comment { text: String, preserve: bool },
    Str(String),
    Url(String),
    LBrace,
    RBrace,
    Semi,
    Colon,
    Comma,
    Space,
    Word(String),
}

fn tokenize_css(src: &str) -> (Vec<CssTok>, Vec<String>) {
    let mut toks = Vec::new();
    let mut warnings = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    let n = chars.len();
    while i < n {
        let ch = chars[i];
        if ch.is_whitespace() {
            while i < n && chars[i].is_whitespace() {
                i += 1;
            }
            if !matches!(toks.last(), Some(CssTok::Space)) {
                toks.push(CssTok::Space);
            }
            continue;
        }
        if ch == '/' && i + 1 < n && chars[i + 1] == '*' {
            let start = i;
            let preserve = i + 2 < n && chars[i + 2] == '!';
            i += 2;
            while i + 1 < n && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            if i + 1 < n {
                i += 2;
            } else {
                i = n;
                warnings.push("Chú thích /* chưa đóng".to_owned());
            }
            toks.push(CssTok::Comment {
                text: chars[start..i].iter().collect(),
                preserve,
            });
            continue;
        }
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let start = i;
            i += 1;
            let mut closed = false;
            while i < n {
                if chars[i] == '\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                if chars[i] == quote {
                    i += 1;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                warnings.push("Chuỗi ký tự chưa đóng ngoặc kép/đơn".to_owned());
            }
            toks.push(CssTok::Str(chars[start..i].iter().collect()));
            continue;
        }
        // url(...) atomic token so data: URIs with ; { } are never split
        if (ch == 'u' || ch == 'U')
            && i + 4 <= n
            && chars[i..i + 4]
                .iter()
                .collect::<String>()
                .eq_ignore_ascii_case("url(")
        {
            let start = i;
            i += 4;
            let mut quote: Option<char> = None;
            let mut depth = 1usize;
            while i < n && depth > 0 {
                let c = chars[i];
                if let Some(q) = quote {
                    if c == '\\' && i + 1 < n {
                        i += 2;
                        continue;
                    }
                    if c == q {
                        quote = None;
                    }
                } else if c == '"' || c == '\'' {
                    quote = Some(c);
                } else if c == '(' {
                    depth += 1;
                } else if c == ')' {
                    depth -= 1;
                }
                i += 1;
            }
            toks.push(CssTok::Url(chars[start..i].iter().collect()));
            continue;
        }
        match ch {
            '{' => {
                toks.push(CssTok::LBrace);
                i += 1;
            }
            '}' => {
                toks.push(CssTok::RBrace);
                i += 1;
            }
            ';' => {
                toks.push(CssTok::Semi);
                i += 1;
            }
            ':' => {
                toks.push(CssTok::Colon);
                i += 1;
            }
            ',' => {
                toks.push(CssTok::Comma);
                i += 1;
            }
            _ => {
                let start = i;
                while i < n {
                    let c = chars[i];
                    if c.is_whitespace()
                        || matches!(c, '{' | '}' | ';' | ':' | ',' | '"' | '\'')
                        || (c == '/' && i + 1 < n && chars[i + 1] == '*')
                    {
                        break;
                    }
                    i += 1;
                }
                toks.push(CssTok::Word(chars[start..i].iter().collect()));
            }
        }
    }
    (toks, warnings)
}

fn push_trimmed_space(out: &mut String) {
    while out.ends_with(' ') || out.ends_with('\t') {
        out.pop();
    }
}

fn is_decl_colon<'a>(mut rest: impl Iterator<Item = &'a CssTok>) -> bool {
    rest.find_map(|t| match t {
        CssTok::Semi | CssTok::RBrace => Some(true),
        CssTok::LBrace => Some(false),
        _ => None,
    })
    .unwrap_or(false)
}

pub fn format_css_safe(src: &str, indent_unit: &str) -> (String, Vec<String>) {
    let (toks, mut warnings) = tokenize_css(src);
    let mut out = String::with_capacity(src.len() + 64);
    let mut depth = 0usize;
    let indent_str = |d: usize| indent_unit.repeat(d);

    for (idx, tok) in toks.iter().enumerate() {
        let next = toks.get(idx + 1);
        match tok {
            CssTok::Comment { text, .. } => {
                if !out.is_empty() && !out.ends_with('\n') && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push_str(text);
                out.push('\n');
                out.push_str(&indent_str(depth));
            }
            CssTok::Str(s) | CssTok::Url(s) | CssTok::Word(s) => out.push_str(s),
            CssTok::LBrace => {
                push_trimmed_space(&mut out);
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push(' ');
                }
                out.push_str("{\n");
                depth += 1;
                out.push_str(&indent_str(depth));
            }
            CssTok::RBrace => {
                if depth == 0 {
                    warnings.push("Thừa dấu đóng ngoặc `}`".to_owned());
                }
                depth = depth.saturating_sub(1);
                push_trimmed_space(&mut out);
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&indent_str(depth));
                out.push_str("}\n");
                if depth > 0 {
                    out.push_str(&indent_str(depth));
                }
            }
            CssTok::Semi => {
                push_trimmed_space(&mut out);
                out.push(';');
                if !matches!(next, Some(CssTok::RBrace)) {
                    out.push('\n');
                    out.push_str(&indent_str(depth));
                }
            }
            CssTok::Colon => {
                let is_decl = is_decl_colon(toks[idx + 1..].iter());
                if is_decl {
                    push_trimmed_space(&mut out);
                }
                out.push(':');
                if is_decl && !matches!(next, Some(CssTok::Space)) {
                    out.push(' ');
                }
            }
            CssTok::Comma => {
                push_trimmed_space(&mut out);
                out.push(',');
                if !matches!(next, Some(CssTok::Space)) {
                    out.push(' ');
                }
            }
            CssTok::Space => {
                if !out.is_empty()
                    && !out.ends_with('\n')
                    && !out.ends_with(' ')
                    && !out.ends_with('\t')
                    && !matches!(
                        next,
                        Some(CssTok::LBrace | CssTok::RBrace | CssTok::Semi | CssTok::Comma)
                    )
                {
                    out.push(' ');
                }
            }
        }
    }
    if depth > 0 {
        warnings.push(format!("Thiếu {depth} dấu đóng ngoặc `}}`"));
    }
    (out.trim().to_owned(), warnings)
}

pub fn minify_css_safe(src: &str) -> (String, Vec<String>) {
    let (toks, mut warnings) = tokenize_css(src);
    let mut out = String::with_capacity(src.len());
    let mut depth = 0usize;
    let filtered: Vec<&CssTok> = toks
        .iter()
        .filter(|t| {
            !matches!(
                t,
                CssTok::Comment {
                    preserve: false,
                    ..
                }
            )
        })
        .collect();
    for (idx, tok) in filtered.iter().enumerate() {
        let prev = idx.checked_sub(1).and_then(|i| filtered.get(i)).copied();
        let next = filtered.get(idx + 1).copied();
        match tok {
            CssTok::Comment { text, .. } => out.push_str(text),
            CssTok::Str(s) | CssTok::Url(s) => out.push_str(s),
            CssTok::Word(w) => {
                let lw = w.to_ascii_lowercase();
                if matches!(lw.as_str(), "0px" | "0em" | "0rem" | "0pt" | "0vh" | "0vw") {
                    out.push('0');
                } else {
                    out.push_str(w);
                }
            }
            CssTok::LBrace => {
                push_trimmed_space(&mut out);
                depth += 1;
                out.push('{');
            }
            CssTok::RBrace => {
                if depth == 0 {
                    warnings.push("Thừa dấu đóng ngoặc `}`".to_owned());
                }
                depth = depth.saturating_sub(1);
                push_trimmed_space(&mut out);
                out.push('}');
            }
            CssTok::Semi => {
                push_trimmed_space(&mut out);
                if !matches!(next, Some(CssTok::RBrace) | None) {
                    out.push(';');
                }
            }
            CssTok::Colon => {
                let is_decl = is_decl_colon(filtered[idx + 1..].iter().copied());
                if is_decl {
                    push_trimmed_space(&mut out);
                }
                out.push(':');
            }
            CssTok::Comma => {
                push_trimmed_space(&mut out);
                out.push(',');
            }
            CssTok::Space => {
                // Keep descendant combinator spaces! Drop only around delimiters where CSS syntax allows.
                let drop_prev = matches!(
                    prev,
                    Some(
                        CssTok::LBrace
                            | CssTok::RBrace
                            | CssTok::Semi
                            | CssTok::Comma
                            | CssTok::Colon
                    ) | None
                );
                let drop_next = matches!(
                    next,
                    Some(CssTok::LBrace | CssTok::RBrace | CssTok::Semi | CssTok::Comma) | None
                );
                if !drop_prev && !drop_next && !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
        }
    }
    if depth > 0 {
        warnings.push(format!("Thiếu {depth} dấu đóng ngoặc `}}`"));
    }
    (out, warnings)
}

pub fn run_css_beautifier(input: &Value) -> Result<ToolOutput> {
    let raw = text(input)?;
    let mode = str_field(input, &["mode", "action"])
        .unwrap_or("format")
        .trim()
        .to_ascii_lowercase();
    let indent = match input.get("indent") {
        Some(Value::Number(n)) if n.as_u64() == Some(4) => "    ",
        Some(Value::String(s)) if s == "tab" || s == "\t" => "\t",
        _ => "  ",
    };
    let (out, warnings) = if mode == "minify" {
        minify_css_safe(&raw)
    } else {
        format_css_safe(&raw, indent)
    };
    let before = raw.len();
    let after = out.len();
    let mut tool_out = ToolOutput::json(json!({
        "mode": mode,
        "text": out,
        "bytes_before": before,
        "bytes_after": after,
        "saved_bytes": before as isize - after as isize,
        "syntax_warnings": warnings
    }));
    for w in warnings {
        tool_out = tool_out.with_warning(w);
    }
    Ok(tool_out)
}

pub fn run_css_playground(input: &Value) -> Result<ToolOutput> {
    let template = str_field(input, &["template"]).unwrap_or("");
    let default_css = match template {
        "card" => ".card { max-width: 360px; padding: 24px; border-radius: 16px; border: 1px solid #e5e7eb; box-shadow: 0 12px 24px -12px rgba(0,0,0,.15); }",
        "grid" => ".grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 16px; } .cell { background: #0f766e; color: #fff; padding: 16px; border-radius: 8px; text-align: center; }",
        "button" => ".btn { background: #0f766e; color: #fff; border: none; padding: 12px 24px; border-radius: 10px; font-weight: 700; }",
        _ => "",
    };
    let css = str_field(
        input,
        &["css", "text", "content", "input", "value", "source"],
    )
    .unwrap_or(default_css);
    if css.is_empty() && str_field(input, &["html"]).is_none() && template.is_empty() {
        return Err(ToolError::field(
            "text",
            "thiếu trường văn bản `text` hoặc `css`",
        ));
    }
    let raw_html = str_field(input, &["html"]).unwrap_or(match template {
        "grid" => "<div class=\"grid\"><div class=\"cell\">1</div><div class=\"cell\">2</div><div class=\"cell\">3</div></div>",
        "button" => "<button class=\"btn\">Omni Utility CSS</button>",
        _ => "<h1>CSS playground</h1><p>Chỉnh HTML &amp; CSS ở đây.</p><div class=\"card preview\">Preview</div>",
    });
    // Strip all scripts/event handlers safely via ammonia
    let safe_body = ammonia::Builder::default()
        .add_generic_attributes(&["class", "id"])
        .clean(raw_html)
        .to_string();
    let safe_css = RE_STYLE_CLOSE.replace_all(css, "\\3c /style");
    let html = format!(
        "<!doctype html><meta charset=utf-8><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline';\"><style>body{{font-family:system-ui;padding:2rem}}{safe_css}</style>{safe_body}"
    );
    Ok(ToolOutput {
        result: json!({"sandbox": true, "template": template, "html": safe_body}),
        artifacts: vec![Artifact::new(
            "css-playground.html",
            "text/html",
            html.into_bytes(),
        )],
        warnings: Vec::new(),
    })
}
