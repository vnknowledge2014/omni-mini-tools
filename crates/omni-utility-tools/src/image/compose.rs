//! Annotations (caption/callouts, multi-layer text, meme, watermark, redact) and layouts (stitch, contact/sprite sheets, grid split).

use super::helpers::*;
use crate::common::*;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use imageproc::drawing::draw_filled_rect_mut;
use omni_utility_core::{
    sanitize_filename, Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput,
};
use serde_json::{json, Value};

fn hex_str(c: Rgba<u8>) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn render_svg_overlay(w: u32, h: u32, inner_svg: &str) -> Result<RgbaImage> {
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{inner_svg}</svg>"##
    );
    render_svg_str(&svg, Some(w), Some(h), None)
}

struct MemeTextOpts<'a> {
    w: u32,
    y_start: f32,
    line_h: f32,
    size: f32,
    fill_hex: &'a str,
    stroke_hex: &'a str,
    stroke_w: f32,
}

fn render_meme_text_svg(lines: &[String], opts: MemeTextOpts<'_>) -> String {
    let mut svg = String::new();
    let cx = f64::from(opts.w) * 0.5;
    for (idx, line) in lines.iter().enumerate() {
        let ly = opts.y_start + idx as f32 * opts.line_h + opts.size * 0.85;
        let esc = html_escape(line);
        if opts.stroke_w > 0.0 {
            svg.push_str(&format!(
                r##"<text x="{cx:.1}" y="{ly:.1}" text-anchor="middle" font-family="Noto Sans" font-weight="bold" font-size="{size:.1}" fill="none" stroke="{stroke_hex}" stroke-width="{sw:.1}" stroke-linejoin="round" stroke-linecap="round">{esc}</text>"##,
                size = opts.size,
                stroke_hex = opts.stroke_hex,
                sw = opts.stroke_w * 2.0
            ));
        }
        svg.push_str(&format!(
            r##"<text x="{cx:.1}" y="{ly:.1}" text-anchor="middle" font-family="Noto Sans" font-weight="bold" font-size="{size:.1}" fill="{fill_hex}">{esc}</text>"##,
            size = opts.size,
            fill_hex = opts.fill_hex
        ));
    }
    svg
}

pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let format = input_format(input, "png");
    let quality = input_quality(input, 82);
    let lossless = input_lossless(input);
    let bg_opt = str_field(input, &["background", "bg"]).and_then(|s| parse_color(s, 255));

    match slug {
        "annotate-image" => {
            let img = load(input, opts)?;
            let (iw, ih) = img.dimensions();
            let text = str_field(input, &["caption", "text"]).unwrap_or("");
            let position = str_field(input, &["position"]).unwrap_or("bottom");
            let mode = str_field(input, &["mode"]).unwrap_or("outside");
            let align = str_field(input, &["align"]).unwrap_or("center");
            let size = f64_or(input, "size", (f64::from(iw) / 22.0).clamp(16.0, 96.0))
                .clamp(10.0, 256.0) as f32;
            let padding = u64_or(input, "padding", 20).clamp(4, 128) as u32;
            let bar_bg = parse_color(
                str_field(input, &["background", "bg"]).unwrap_or("#111827"),
                255,
            )
            .unwrap_or(Rgba([17, 24, 39, 255]));
            let fg = parse_color(str_field(input, &["color"]).unwrap_or("#ffffff"), 255)
                .unwrap_or(Rgba([255, 255, 255, 255]));
            let max_text_w = iw.saturating_sub(padding * 2).max(16);
            let lines = if let Some(font) = NOTO_FONT.as_ref() {
                if text.is_empty() {
                    vec![]
                } else {
                    wrap_text_measured(font, size, text, max_text_w as f32)
                }
            } else {
                vec![]
            };
            let line_h = size * 1.3;
            let bar_h = if lines.is_empty() {
                0
            } else {
                (lines.len() as f32 * line_h).ceil() as u32 + padding * 2
            };

            let mut out = if bar_h > 0 && mode != "overlay" {
                let total_h = ih.saturating_add(bar_h).min(16384);
                let mut canvas = RgbaImage::from_pixel(iw, total_h, bar_bg);
                let img_y = if position == "top" { bar_h as i32 } else { 0 };
                let text_y = if position == "top" {
                    padding as i32
                } else {
                    (ih + padding) as i32
                };
                overlay_alpha(&mut canvas, &img.to_rgba8(), 0, img_y);
                draw_wrapped_alpha(
                    &mut canvas,
                    text,
                    WrappedTextBox {
                        x: padding as i32,
                        y: text_y,
                        size,
                        color: fg,
                        max_width: max_text_w,
                        align,
                    },
                );
                canvas
            } else {
                let mut canvas = img.to_rgba8();
                if bar_h > 0 {
                    let opacity = f64_or(input, "opacity", 0.72).clamp(0.05, 1.0);
                    let eff_bar_h = bar_h.min(ih);
                    let by = if position == "top" {
                        0
                    } else {
                        ih.saturating_sub(eff_bar_h)
                    };
                    let band_col = Rgba([
                        bar_bg[0],
                        bar_bg[1],
                        bar_bg[2],
                        (opacity * 255.0).round() as u8,
                    ]);
                    for y in by..(by + eff_bar_h) {
                        for x in 0..iw {
                            blend_pixel_over(canvas.get_pixel_mut(x, y), band_col);
                        }
                    }
                    draw_wrapped_alpha(
                        &mut canvas,
                        text,
                        WrappedTextBox {
                            x: padding as i32,
                            y: (by + padding.min(eff_bar_h / 4)) as i32,
                            size,
                            color: fg,
                            max_width: max_text_w,
                            align,
                        },
                    );
                }
                canvas
            };

            // Optional vector callouts / arrows / badges
            if let Some(callouts) = input.get("callouts").and_then(Value::as_array) {
                let mut svg_body = String::new();
                for c in callouts.iter().take(64) {
                    let kind = c.get("kind").and_then(Value::as_str).unwrap_or("callout");
                    let x = c.get("x").and_then(Value::as_f64).unwrap_or(24.0);
                    let y = c.get("y").and_then(Value::as_f64).unwrap_or(24.0);
                    let col = sanitize_svg_color(
                        c.get("color").and_then(Value::as_str).unwrap_or("#ef4444"),
                    );
                    let txt = html_escape(c.get("text").and_then(Value::as_str).unwrap_or(""));
                    match kind {
                        "arrow" => {
                            let x2 = c.get("x2").and_then(Value::as_f64).unwrap_or(x + 80.0);
                            let y2 = c.get("y2").and_then(Value::as_f64).unwrap_or(y + 40.0);
                            let sw = c.get("stroke_width").and_then(Value::as_f64).unwrap_or(4.0);
                            let ang = (y2 - y).atan2(x2 - x);
                            let head = 14.0;
                            let a1 = ang + 2.6;
                            let a2 = ang - 2.6;
                            svg_body.push_str(&format!(
                                r##"<line x1="{x:.1}" y1="{y:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="{col}" stroke-width="{sw:.1}" stroke-linecap="round"/><polygon points="{x2:.1},{y2:.1} {hx1:.1},{hy1:.1} {hx2:.1},{hy2:.1}" fill="{col}"/>"##,
                                hx1 = x2 + head * a1.cos(),
                                hy1 = y2 + head * a1.sin(),
                                hx2 = x2 + head * a2.cos(),
                                hy2 = y2 + head * a2.sin(),
                            ));
                        }
                        "badge" => {
                            let r = c.get("radius").and_then(Value::as_f64).unwrap_or(16.0);
                            svg_body.push_str(&format!(
                                r##"<circle cx="{x:.1}" cy="{y:.1}" r="{r:.1}" fill="{col}"/><text x="{x:.1}" y="{ty:.1}" text-anchor="middle" font-family="Noto Sans" font-weight="bold" font-size="{fs:.1}" fill="#ffffff">{txt}</text>"##,
                                ty = y + r * 0.35,
                                fs = r * 1.05
                            ));
                        }
                        _ => {
                            let bw = (txt.chars().count().max(3) as f64 * 9.5 + 24.0)
                                .min(f64::from(out.width()));
                            let bh = 34.0;
                            svg_body.push_str(&format!(
                                r##"<rect x="{x:.1}" y="{y:.1}" width="{bw:.1}" height="{bh:.1}" rx="8" fill="{col}"/><text x="{tx:.1}" y="{ty:.1}" font-family="Noto Sans" font-weight="bold" font-size="16" fill="#ffffff">{txt}</text>"##,
                                tx = x + 12.0,
                                ty = y + 23.0
                            ));
                        }
                    }
                }
                if !svg_body.is_empty() {
                    let overlay = render_svg_overlay(out.width(), out.height(), &svg_body)?;
                    overlay_alpha(&mut out, &overlay, 0, 0);
                }
            }

            let (rw, rh) = out.dimensions();
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(out),
                "captioned",
                &format,
                quality,
                bg_opt,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"width": rw, "height": rh, "mode": mode, "position": position}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "add-text-to-image" => {
            let img = load(input, opts)?;
            let (iw, ih) = img.dimensions();
            let mut layers: Vec<Value> = input
                .get("layers")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if layers.is_empty() {
                if let Some(txt) = str_field(input, &["text", "caption"]) {
                    let mut single = input.clone();
                    single["text"] = Value::String(txt.to_owned());
                    layers.push(single);
                }
            }
            let mut svg_body = String::new();
            for layer in layers.iter().take(64) {
                let txt = layer
                    .get("text")
                    .or_else(|| layer.get("caption"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if txt.is_empty() {
                    continue;
                }
                let size = f64_or(layer, "size", 48.0).clamp(6.0, 512.0) as f32;
                let x = f64_or(layer, "x", 40.0);
                let y = f64_or(layer, "y", f64::from(ih) * 0.75);
                let fill = sanitize_svg_color(
                    layer
                        .get("color")
                        .and_then(Value::as_str)
                        .unwrap_or("#ffffff"),
                );
                let stroke_col = layer
                    .get("stroke_color")
                    .and_then(Value::as_str)
                    .map(sanitize_svg_color);
                let stroke_w = f64_or(layer, "stroke_width", 0.0).clamp(0.0, 32.0);
                let opacity = f64_or(layer, "opacity", 1.0).clamp(0.0, 1.0);
                let angle = layer
                    .get("rotation")
                    .or_else(|| layer.get("angle"))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let bold = bool_or(layer, "bold", false);
                let italic = bool_or(layer, "italic", false);
                let shadow = bool_or(layer, "shadow", false);
                let align = layer.get("align").and_then(Value::as_str).unwrap_or("left");
                let font_family = if layer.get("font").and_then(Value::as_str) == Some("mono") {
                    "Noto Sans Mono"
                } else {
                    "Noto Sans"
                };
                let max_w = f64_or(
                    layer,
                    "max_width",
                    f64::from(iw).saturating_sub_or_floor(x.max(0.0)),
                )
                .max(32.0);
                let lines = if let Some(font) = NOTO_FONT.as_ref() {
                    wrap_text_measured(font, size, txt, max_w as f32)
                } else {
                    vec![txt.to_owned()]
                };
                let line_h = f64::from(size) * 1.28;
                let anchor = match align {
                    "center" => "middle",
                    "right" => "end",
                    _ => "start",
                };
                let ax = match align {
                    "center" => x + max_w * 0.5,
                    "right" => x + max_w,
                    _ => x,
                };

                svg_body.push_str(&format!(
                    r#"<g opacity="{opacity:.3}" transform="rotate({angle:.2} {ax:.1} {y:.1})">"#
                ));
                if let Some(bg_hex) = layer.get("background").and_then(Value::as_str) {
                    let sbg = sanitize_svg_color(bg_hex);
                    let pad = f64_or(layer, "bg_padding", 12.0);
                    let rect_h = lines.len() as f64 * line_h + pad * 2.0;
                    let rect_w = if let Some(font) = NOTO_FONT.as_ref() {
                        lines
                            .iter()
                            .map(|l| f64::from(measure_text(font, size, l).0))
                            .fold(0.0_f64, f64::max)
                            + pad * 2.0
                    } else {
                        max_w
                    };
                    let rx = match align {
                        "center" => ax - rect_w * 0.5,
                        "right" => ax - rect_w,
                        _ => ax - pad,
                    };
                    svg_body.push_str(&format!(
                        r##"<rect x="{rx:.1}" y="{ry:.1}" width="{rect_w:.1}" height="{rect_h:.1}" rx="8" fill="{sbg}"/>"##,
                        ry = y - pad
                    ));
                }
                let fw = if bold { "bold" } else { "normal" };
                let fs = if italic { "italic" } else { "normal" };
                for (li, line) in lines.iter().enumerate() {
                    let ly = y + li as f64 * line_h + f64::from(size) * 0.85;
                    let esc = html_escape(line);
                    if shadow {
                        svg_body.push_str(&format!(
                            r##"<text x="{sx:.1}" y="{sy:.1}" text-anchor="{anchor}" font-family="{font_family}" font-weight="{fw}" font-style="{fs}" font-size="{size:.1}" fill="rgba(0,0,0,0.45)">{esc}</text>"##,
                            sx = ax + 2.0,
                            sy = ly + 3.0
                        ));
                    }
                    if stroke_w > 0.0 {
                        let sc = stroke_col.as_deref().unwrap_or("#000000");
                        svg_body.push_str(&format!(
                            r##"<text x="{ax:.1}" y="{ly:.1}" text-anchor="{anchor}" font-family="{font_family}" font-weight="{fw}" font-style="{fs}" font-size="{size:.1}" fill="none" stroke="{sc}" stroke-width="{sw:.1}" stroke-linejoin="round">{esc}</text>"##,
                            sw = stroke_w * 2.0
                        ));
                    }
                    svg_body.push_str(&format!(
                        r##"<text x="{ax:.1}" y="{ly:.1}" text-anchor="{anchor}" font-family="{font_family}" font-weight="{fw}" font-style="{fs}" font-size="{size:.1}" fill="{fill}">{esc}</text>"##
                    ));
                }
                svg_body.push_str("</g>");
            }

            let mut out = img.to_rgba8();
            if !svg_body.is_empty() {
                let overlay = render_svg_overlay(iw, ih, &svg_body)?;
                overlay_alpha(&mut out, &overlay, 0, 0);
            }
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(out),
                "annotated",
                &format,
                quality,
                bg_opt,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"width": iw, "height": ih, "layers": layers.len()}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "meme-generator" => {
            let img = load(input, opts)?;
            let (iw, ih) = img.dimensions();
            let uppercase = bool_or(input, "uppercase", true);
            let style = str_field(input, &["style"]).unwrap_or("classic");
            let raw_top = str_field(input, &["top_text", "top"]);
            let raw_bot = str_field(input, &["bottom_text", "bottom"]);
            let (top_s, bot_s) = match (raw_top, raw_bot) {
                (Some(t), Some(b)) => (t.to_owned(), b.to_owned()),
                (Some(t), None) => (t.to_owned(), String::new()),
                (None, Some(b)) => (String::new(), b.to_owned()),
                (None, None) => {
                    let fb = str_field(input, &["text", "caption"]).unwrap_or("");
                    if let Some((a, b)) = fb.split_once('\n') {
                        (a.to_owned(), b.to_owned())
                    } else {
                        (String::new(), fb.to_owned())
                    }
                }
            };
            let fmt_case = |s: String| if uppercase { s.to_uppercase() } else { s };
            let top_text = fmt_case(top_s);
            let bot_text = fmt_case(bot_s);

            let size = f64_or(input, "size", (f64::from(iw) / 11.0).clamp(18.0, 128.0))
                .clamp(12.0, 256.0) as f32;
            let fill_hex = sanitize_svg_color(str_field(input, &["color"]).unwrap_or(
                if style == "modern" {
                    "#111827"
                } else {
                    "#ffffff"
                },
            ));
            let stroke_hex =
                sanitize_svg_color(str_field(input, &["stroke_color"]).unwrap_or("#000000"));
            let stroke_w = f64_or(
                input,
                "stroke_width",
                if style == "modern" {
                    0.0
                } else {
                    f64::from(size) * 0.09
                },
            )
            .clamp(0.0, 24.0) as f32;

            let max_w = (f64::from(iw) * 0.92).max(24.0) as f32;
            let line_h = size * 1.18;
            let wrap = |t: &str| -> Vec<String> {
                if t.is_empty() {
                    vec![]
                } else if let Some(font) = NOTO_FONT.as_ref() {
                    wrap_text_measured(font, size, t, max_w)
                } else {
                    vec![t.to_owned()]
                }
            };

            let out = if style == "modern" || style == "white-bar" {
                let header_lines = wrap(if !top_text.is_empty() {
                    &top_text
                } else {
                    &bot_text
                });
                let pad = (size * 0.55).round() as u32;
                let header_h = if header_lines.is_empty() {
                    0
                } else {
                    (header_lines.len() as f32 * line_h).ceil() as u32 + pad * 2
                };
                let mut canvas =
                    RgbaImage::from_pixel(iw, ih + header_h, Rgba([255, 255, 255, 255]));
                overlay_alpha(&mut canvas, &img.to_rgba8(), 0, header_h as i32);
                if !header_lines.is_empty() {
                    let svg = render_meme_text_svg(
                        &header_lines,
                        MemeTextOpts {
                            w: iw,
                            y_start: pad as f32,
                            line_h,
                            size,
                            fill_hex: &fill_hex,
                            stroke_hex: "#ffffff",
                            stroke_w: 0.0,
                        },
                    );
                    let overlay = render_svg_overlay(iw, header_h, &svg)?;
                    overlay_alpha(&mut canvas, &overlay, 0, 0);
                }
                canvas
            } else {
                let top_lines = wrap(&top_text);
                let bot_lines = wrap(&bot_text);
                let margin = (f64::from(ih) * 0.04).max(6.0) as f32;
                let mut svg = String::new();
                if !top_lines.is_empty() {
                    svg.push_str(&render_meme_text_svg(
                        &top_lines,
                        MemeTextOpts {
                            w: iw,
                            y_start: margin,
                            line_h,
                            size,
                            fill_hex: &fill_hex,
                            stroke_hex: &stroke_hex,
                            stroke_w,
                        },
                    ));
                }
                if !bot_lines.is_empty() {
                    let total_bh = bot_lines.len() as f32 * line_h;
                    let by = (ih as f32 - margin - total_bh).max(margin);
                    svg.push_str(&render_meme_text_svg(
                        &bot_lines,
                        MemeTextOpts {
                            w: iw,
                            y_start: by,
                            line_h,
                            size,
                            fill_hex: &fill_hex,
                            stroke_hex: &stroke_hex,
                            stroke_w,
                        },
                    ));
                }
                let mut canvas = img.to_rgba8();
                if !svg.is_empty() {
                    let overlay = render_svg_overlay(iw, ih, &svg)?;
                    overlay_alpha(&mut canvas, &overlay, 0, 0);
                }
                canvas
            };

            let (rw, rh) = out.dimensions();
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(out),
                "meme",
                &format,
                quality,
                bg_opt,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"width": rw, "height": rh, "style": style}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "watermark-image" => {
            let files: Vec<Value> = if let Some(arr) = input.get("files").and_then(Value::as_array)
            {
                arr.clone()
            } else {
                vec![input.clone()]
            };
            let logo_bytes = bytes_field(input, "logo", Some("logo_path"), opts)
                .or_else(|_| bytes_field(input, "logo_base64", None, opts))
                .or_else(|_| bytes_field(input, "watermark_image", None, opts))
                .ok();
            let logo_img = match logo_bytes {
                Some(b) => Some(load_from_bytes(&b)?),
                None => None,
            };
            let wm_text = str_field(input, &["text", "watermark", "caption"]).unwrap_or(
                if logo_img.is_none() {
                    "© Infinite Agent Labs"
                } else {
                    ""
                },
            );
            let opacity = f64_or(input, "opacity", 0.35).clamp(0.02, 1.0);
            let tile =
                bool_or(input, "tile", false) || str_field(input, &["position"]) == Some("tile");
            let position = str_field(input, &["position"]).unwrap_or("bottom-right");
            let angle = f64_or(input, "angle", if tile { -25.0 } else { 0.0 });
            let logo_scale = f64_or(input, "scale", 0.2).clamp(0.05, 0.8);
            let margin = u64_or(input, "margin", 24).min(256) as i32;
            let color_hex = sanitize_svg_color(str_field(input, &["color"]).unwrap_or("#ffffff"));

            let mut artifacts = Vec::new();
            for (idx, f) in files.iter().enumerate() {
                let base = load(f, opts)?;
                let (iw, ih) = base.dimensions();
                let mut canvas = base.to_rgba8();

                if let Some(ref logo) = logo_img {
                    let target_lw = ((f64::from(iw) * logo_scale).round() as u32).clamp(8, iw);
                    let target_lh = ((f64::from(logo.height()) * f64::from(target_lw)
                        / f64::from(logo.width().max(1)))
                    .round() as u32)
                        .clamp(8, ih);
                    let mut scaled_logo = logo
                        .resize_exact(target_lw, target_lh, FilterType::Lanczos3)
                        .to_rgba8();
                    for p in scaled_logo.pixels_mut() {
                        p[3] = (f64::from(p[3]) * opacity).round().clamp(0.0, 255.0) as u8;
                    }
                    if tile {
                        let step_x = (target_lw + 64) as i32;
                        let step_y = (target_lh + 64) as i32;
                        for y in (0..ih as i32).step_by(step_y as usize) {
                            for x in (0..iw as i32).step_by(step_x as usize) {
                                overlay_alpha(&mut canvas, &scaled_logo, x, y);
                            }
                        }
                    } else {
                        let (lx, ly) = match position {
                            "top-left" => (margin, margin),
                            "top-right" => (iw as i32 - target_lw as i32 - margin, margin),
                            "bottom-left" => (margin, ih as i32 - target_lh as i32 - margin),
                            "center" => (
                                (iw as i32 - target_lw as i32) / 2,
                                (ih as i32 - target_lh as i32) / 2,
                            ),
                            _ => (
                                iw as i32 - target_lw as i32 - margin,
                                ih as i32 - target_lh as i32 - margin,
                            ),
                        };
                        overlay_alpha(&mut canvas, &scaled_logo, lx, ly);
                    }
                }

                if !wm_text.is_empty() {
                    let size = f64_or(input, "size", (f64::from(iw) / 18.0).clamp(14.0, 96.0))
                        .clamp(10.0, 256.0) as f32;
                    let esc = html_escape(wm_text);
                    let mut svg = String::new();
                    if tile {
                        let tw = NOTO_FONT.as_ref().map_or(f64::from(size) * 4.0, |fn_| {
                            f64::from(measure_text(fn_, size, wm_text).0)
                        });
                        let gap = f64_or(input, "gap", 80.0).clamp(16.0, 400.0);
                        let step_x = (tw + gap).max(64.0);
                        let step_y = (f64::from(size) * 2.5 + gap * 0.6).max(48.0);
                        let mut row = 0usize;
                        let mut y = -f64::from(ih) * 0.25;
                        while y < f64::from(ih) * 1.25 {
                            let offset = if row % 2 == 1 { step_x * 0.5 } else { 0.0 };
                            let mut x = -f64::from(iw) * 0.25 + offset;
                            while x < f64::from(iw) * 1.25 {
                                svg.push_str(&format!(
                                    r##"<text x="{x:.1}" y="{y:.1}" transform="rotate({angle:.1} {x:.1} {y:.1})" font-family="Noto Sans" font-weight="bold" font-size="{size:.1}" fill="{color_hex}" fill-opacity="{opacity:.3}">{esc}</text>"##
                                ));
                                x += step_x;
                            }
                            y += step_y;
                            row += 1;
                        }
                    } else {
                        let (tx, ty, anchor) = match position {
                            "top-left" => (
                                f64::from(margin),
                                f64::from(margin) + f64::from(size),
                                "start",
                            ),
                            "top-right" => (
                                f64::from(iw) - f64::from(margin),
                                f64::from(margin) + f64::from(size),
                                "end",
                            ),
                            "bottom-left" => (
                                f64::from(margin),
                                (f64::from(ih) - f64::from(margin)).max(f64::from(size)),
                                "start",
                            ),
                            "center" => (
                                f64::from(iw) * 0.5,
                                f64::from(ih) * 0.5 + f64::from(size) * 0.35,
                                "middle",
                            ),
                            _ => (
                                f64::from(iw) - f64::from(margin),
                                (f64::from(ih) - f64::from(margin)).max(f64::from(size)),
                                "end",
                            ),
                        };
                        svg.push_str(&format!(
                            r##"<text x="{tx:.1}" y="{ty:.1}" text-anchor="{anchor}" transform="rotate({angle:.1} {tx:.1} {ty:.1})" font-family="Noto Sans" font-weight="bold" font-size="{size:.1}" fill="{color_hex}" fill-opacity="{opacity:.3}">{esc}</text>"##
                        ));
                    }
                    let overlay = render_svg_overlay(iw, ih, &svg)?;
                    overlay_alpha(&mut canvas, &overlay, 0, 0);
                }

                let stem = if files.len() == 1 {
                    "watermarked".to_owned()
                } else {
                    f.get("name")
                        .and_then(Value::as_str)
                        .and_then(|s| s.rsplit_once('.').map(|(a, _)| a).or(Some(s)))
                        .map_or_else(|| format!("watermarked-{idx}"), sanitize_filename)
                };
                artifacts.push(art_with_options(
                    &DynamicImage::ImageRgba8(canvas),
                    &stem,
                    &format,
                    quality,
                    bg_opt,
                    lossless,
                    false,
                )?);
            }
            let count = artifacts.len();
            if count > 1 || bool_or(input, "zip", false) {
                let entries: Vec<(String, Vec<u8>)> = artifacts
                    .iter()
                    .map(|a| (a.filename.clone(), a.bytes.clone()))
                    .collect();
                artifacts.push(make_zip_artifact("watermarked.zip", &entries)?);
            }
            Ok(ToolOutput {
                result: json!({"count": count, "position": position, "tile": tile, "opacity": opacity}),
                artifacts,
                warnings: vec![],
            })
        }
        "redact-image" => {
            let img = load(input, opts)?;
            let (iw, ih) = img.dimensions();
            let mut out = img.to_rgba8();
            let default_mode = str_field(input, &["mode", "type"]).unwrap_or("solid");
            let default_col = hex_rgba(str_field(input, &["color"]).unwrap_or("#000000"), 255);
            let default_intensity = f64_or(input, "intensity", 16.0).clamp(2.0, 64.0);

            let mut regions: Vec<Value> = input
                .get("boxes")
                .or_else(|| input.get("regions"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if regions.is_empty() {
                regions.push(json!({
                    "x": u64_or(input, "x", 0),
                    "y": u64_or(input, "y", 0),
                    "width": input.get("box_width").or_else(|| input.get("width")).and_then(Value::as_u64).unwrap_or(u64::from(iw / 2).max(1)),
                    "height": input.get("box_height").or_else(|| input.get("height")).and_then(Value::as_u64).unwrap_or(u64::from(ih / 4).max(1)),
                    "mode": default_mode,
                    "color": hex_str(default_col),
                    "intensity": default_intensity,
                }));
            }

            for r in regions.iter().take(128) {
                let bx = (u64_or(r, "x", 0).min(u64::from(iw.saturating_sub(1)))) as u32;
                let by = (u64_or(r, "y", 0).min(u64::from(ih.saturating_sub(1)))) as u32;
                let bw = (r
                    .get("box_width")
                    .or_else(|| r.get("width"))
                    .or_else(|| r.get("w"))
                    .and_then(Value::as_u64)
                    .unwrap_or(100) as u32)
                    .clamp(1, iw.saturating_sub(bx).max(1));
                let bh = (r
                    .get("box_height")
                    .or_else(|| r.get("height"))
                    .or_else(|| r.get("h"))
                    .and_then(Value::as_u64)
                    .unwrap_or(40) as u32)
                    .clamp(1, ih.saturating_sub(by).max(1));
                let mode = r
                    .get("mode")
                    .and_then(Value::as_str)
                    .unwrap_or(default_mode);
                let intensity = r
                    .get("intensity")
                    .and_then(Value::as_f64)
                    .unwrap_or(default_intensity);

                match mode {
                    "blur" => {
                        let pad = (intensity * 1.5).ceil() as u32;
                        let px0 = bx.saturating_sub(pad);
                        let py0 = by.saturating_sub(pad);
                        let px1 = (bx + bw + pad).min(iw);
                        let py1 = (by + bh + pad).min(ih);
                        let sub = DynamicImage::ImageRgba8(out.clone())
                            .crop_imm(px0, py0, (px1 - px0).max(1), (py1 - py0).max(1))
                            .to_rgba8();
                        let blurred = imageproc::filter::gaussian_blur_f32(
                            &sub,
                            intensity.clamp(1.0, 40.0) as f32,
                        );
                        for yy in 0..bh {
                            for xx in 0..bw {
                                let p = *blurred.get_pixel(bx - px0 + xx, by - py0 + yy);
                                out.put_pixel(bx + xx, by + yy, p);
                            }
                        }
                    }
                    "pixelate" | "mosaic" => {
                        let block = (intensity.round() as u32).clamp(2, 64);
                        let mut yy = 0u32;
                        while yy < bh {
                            let mut xx = 0u32;
                            let bh_blk = block.min(bh - yy);
                            while xx < bw {
                                let bw_blk = block.min(bw - xx);
                                let mut sum = [0u64; 4];
                                let mut cnt = 0u64;
                                for dy in 0..bh_blk {
                                    for dx in 0..bw_blk {
                                        let p = out.get_pixel(bx + xx + dx, by + yy + dy);
                                        for c in 0..4 {
                                            sum[c] += u64::from(p[c]);
                                        }
                                        cnt += 1;
                                    }
                                }
                                let avg = Rgba([
                                    (sum[0] / cnt.max(1)) as u8,
                                    (sum[1] / cnt.max(1)) as u8,
                                    (sum[2] / cnt.max(1)) as u8,
                                    (sum[3] / cnt.max(1)) as u8,
                                ]);
                                for dy in 0..bh_blk {
                                    for dx in 0..bw_blk {
                                        out.put_pixel(bx + xx + dx, by + yy + dy, avg);
                                    }
                                }
                                xx += bw_blk;
                            }
                            yy += bh_blk;
                        }
                    }
                    _ => {
                        let col = r
                            .get("color")
                            .and_then(Value::as_str)
                            .and_then(|s| parse_color(s, 255))
                            .unwrap_or(default_col);
                        draw_filled_rect_mut(
                            &mut out,
                            imageproc::rect::Rect::at(bx as i32, by as i32).of_size(bw, bh),
                            col,
                        );
                    }
                }
            }

            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(out),
                "redacted",
                &format,
                quality,
                bg_opt,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"width": iw, "height": ih, "regions": regions.len(), "mode": default_mode}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "merge-images" | "stitch-images-horizontal" | "stitch-images-vertical" => {
            let files = input
                .get("files")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if files.is_empty() {
                return Err(ToolError::field("files", "at least one image is required"));
            }
            let mut imgs = Vec::with_capacity(files.len());
            for f in &files {
                let raw = bytes(f, opts)?;
                if let Ok(im) = load_from_bytes(&raw) {
                    imgs.push(im);
                }
            }
            if imgs.is_empty() {
                return Err(ToolError::field("files", "could not read image"));
            }
            let layout = str_field(input, &["layout", "direction", "mode"]).unwrap_or(match slug {
                "stitch-images-vertical" => "vertical",
                _ => "horizontal",
            });
            let gap = u64_or(input, "gap", 12).min(256) as u32;
            let padding = u64_or(input, "padding", 0).min(256) as u32;
            let align = str_field(input, &["align"]).unwrap_or("center");
            let match_mode = str_field(input, &["match", "fit"]).unwrap_or("max");
            let canvas_bg = bg_opt.unwrap_or(Rgba([255, 255, 255, 255]));

            let (w, h, positioned): (u32, u32, Vec<(DynamicImage, i32, i32)>) = if layout == "grid"
            {
                let cols = u64_or(input, "columns", 2).clamp(1, 16) as u32;
                let rows = (imgs.len() as u32).div_ceil(cols).max(1);
                let cell_w = imgs
                    .iter()
                    .map(DynamicImage::width)
                    .max()
                    .unwrap_or(1)
                    .max(1);
                let cell_h = imgs
                    .iter()
                    .map(DynamicImage::height)
                    .max()
                    .unwrap_or(1)
                    .max(1);
                let total_w = padding * 2 + cols * cell_w + (cols - 1) * gap;
                let total_h = padding * 2 + rows * cell_h + (rows - 1) * gap;
                let mut pos = Vec::with_capacity(imgs.len());
                for (i, im) in imgs.iter().enumerate() {
                    let r = i as u32 / cols;
                    let c = i as u32 % cols;
                    let fitted = fit_inside(
                        im,
                        cell_w,
                        cell_h,
                        FilterType::Lanczos3,
                        match_mode == "keep",
                    );
                    let cx =
                        padding + c * (cell_w + gap) + (cell_w.saturating_sub(fitted.width())) / 2;
                    let cy =
                        padding + r * (cell_h + gap) + (cell_h.saturating_sub(fitted.height())) / 2;
                    pos.push((fitted, cx as i32, cy as i32));
                }
                (total_w, total_h, pos)
            } else if layout == "vertical" {
                let target_w = match match_mode {
                    "min" => imgs
                        .iter()
                        .map(DynamicImage::width)
                        .min()
                        .unwrap_or(1)
                        .max(1),
                    _ => imgs
                        .iter()
                        .map(DynamicImage::width)
                        .max()
                        .unwrap_or(1)
                        .max(1),
                };
                let scaled: Vec<DynamicImage> = imgs
                    .iter()
                    .map(|im| {
                        if match_mode == "keep" || im.width() == target_w {
                            im.clone()
                        } else {
                            let nh = ((f64::from(im.height()) * f64::from(target_w)
                                / f64::from(im.width().max(1)))
                            .round() as u32)
                                .max(1);
                            im.resize_exact(target_w, nh, FilterType::Lanczos3)
                        }
                    })
                    .collect();
                let n_gaps = gap.saturating_mul((scaled.len() as u32).saturating_sub(1));
                let total_w = target_w + padding * 2;
                let total_h = scaled
                    .iter()
                    .map(DynamicImage::height)
                    .fold(0u32, u32::saturating_add)
                    .saturating_add(n_gaps)
                    .saturating_add(padding * 2)
                    .max(1);
                let mut pos = Vec::with_capacity(scaled.len());
                let mut cy = padding;
                for im in scaled {
                    let ox = match align {
                        "start" | "left" => padding,
                        "end" | "right" => padding + target_w.saturating_sub(im.width()),
                        _ => padding + (target_w.saturating_sub(im.width())) / 2,
                    };
                    let ih = im.height();
                    pos.push((im, ox as i32, cy as i32));
                    cy = cy.saturating_add(ih).saturating_add(gap);
                }
                (total_w, total_h, pos)
            } else {
                // horizontal
                let target_h = match match_mode {
                    "min" => imgs
                        .iter()
                        .map(DynamicImage::height)
                        .min()
                        .unwrap_or(1)
                        .max(1),
                    _ => imgs
                        .iter()
                        .map(DynamicImage::height)
                        .max()
                        .unwrap_or(1)
                        .max(1),
                };
                let scaled: Vec<DynamicImage> = imgs
                    .iter()
                    .map(|im| {
                        if match_mode == "keep" || im.height() == target_h {
                            im.clone()
                        } else {
                            let nw = ((f64::from(im.width()) * f64::from(target_h)
                                / f64::from(im.height().max(1)))
                            .round() as u32)
                                .max(1);
                            im.resize_exact(nw, target_h, FilterType::Lanczos3)
                        }
                    })
                    .collect();
                let n_gaps = gap.saturating_mul((scaled.len() as u32).saturating_sub(1));
                let total_w = scaled
                    .iter()
                    .map(DynamicImage::width)
                    .fold(0u32, u32::saturating_add)
                    .saturating_add(n_gaps)
                    .saturating_add(padding * 2)
                    .max(1);
                let total_h = target_h + padding * 2;
                let mut pos = Vec::with_capacity(scaled.len());
                let mut cx = padding;
                for im in scaled {
                    let oy = match align {
                        "start" | "top" => padding,
                        "end" | "bottom" => padding + target_h.saturating_sub(im.height()),
                        _ => padding + (target_h.saturating_sub(im.height())) / 2,
                    };
                    let iw = im.width();
                    pos.push((im, cx as i32, oy as i32));
                    cx = cx.saturating_add(iw).saturating_add(gap);
                }
                (total_w, total_h, pos)
            };

            if w > 16384 || h > 16384 {
                return Err(ToolError::new(
                    ErrorCode::TooLarge,
                    "composed image dimensions exceed the 16384px limit",
                ));
            }
            let mut canvas = RgbaImage::from_pixel(w, h, canvas_bg);
            for (im, ox, oy) in positioned {
                overlay_alpha(&mut canvas, &im.to_rgba8(), ox, oy);
            }
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(canvas),
                "combined",
                &format,
                quality,
                bg_opt,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"width": w, "height": h, "layout": layout, "count": imgs.len()}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "split-image-grid" => {
            let img = load(input, opts)?;
            let cols = u64_or(input, "columns", 3).clamp(1, 64) as u32;
            let rows = u64_or(input, "rows", 3).clamp(1, 64) as u32;
            let mut artifacts = Vec::new();
            let iw = img.width();
            let ih = img.height();
            for r in 0..rows {
                let y0 = r * ih / rows;
                let y1 = ((r + 1) * ih / rows).max(y0 + 1).min(ih);
                for c in 0..cols {
                    let x0 = c * iw / cols;
                    let x1 = ((c + 1) * iw / cols).max(x0 + 1).min(iw);
                    let piece = img.crop_imm(x0, y0, (x1 - x0).max(1), (y1 - y0).max(1));
                    artifacts.push(art_with_options(
                        &piece,
                        &format!("tile-{r}-{c}"),
                        &format,
                        quality,
                        bg_opt,
                        lossless,
                        false,
                    )?);
                }
            }
            let tile_count = artifacts.len();
            if tile_count > 1 && bool_or(input, "zip", false) {
                let entries: Vec<(String, Vec<u8>)> = artifacts
                    .iter()
                    .map(|a| (a.filename.clone(), a.bytes.clone()))
                    .collect();
                artifacts.push(make_zip_artifact("tiles.zip", &entries)?);
            }
            Ok(ToolOutput {
                result: json!({
                    "tiles": tile_count,
                    "tile_width": (iw / cols).max(1),
                    "tile_height": (ih / rows).max(1),
                }),
                artifacts,
                warnings: vec![],
            })
        }
        "contact-sheet-generator" => {
            let files = input
                .get("files")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if files.is_empty() {
                return Err(ToolError::field("files", "at least one image is required"));
            }
            let mut items: Vec<(String, DynamicImage)> = Vec::with_capacity(files.len());
            for (i, f) in files.iter().enumerate() {
                let raw = bytes(f, opts)?;
                if let Ok(im) = load_from_bytes(&raw) {
                    let name = f
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(&format!("img-{i}"))
                        .to_owned();
                    items.push((name, im));
                }
            }
            if items.is_empty() {
                return Err(ToolError::field("files", "could not read image"));
            }
            let cols = u64_or(input, "columns", 3).clamp(1, 64) as u32;
            let cell = u64_or(input, "cell", 300).clamp(16, 1024) as u32;
            let gap = u64_or(input, "gap", 12).min(128) as u32;
            let show_labels = bool_or(input, "labels", true) && cell >= 48;
            let label_h = if show_labels { 26u32 } else { 0 };
            let rows = (items.len() as u32).div_ceil(cols).max(1);
            let w = cols
                .saturating_mul(cell)
                .saturating_add((cols + 1).saturating_mul(gap));
            let h = rows
                .saturating_mul(cell + label_h)
                .saturating_add((rows + 1).saturating_mul(gap));
            if w > 16384 || h > 16384 {
                return Err(ToolError::new(
                    ErrorCode::TooLarge,
                    "sheet dimensions exceed the 16384px limit",
                ));
            }
            let canvas_bg = bg_opt.unwrap_or(Rgba([255, 255, 255, 255]));
            let mut canvas = RgbaImage::from_pixel(w, h, canvas_bg);
            let cover = str_field(input, &["fit"]) == Some("cover");
            for (i, (name, im)) in items.iter().enumerate() {
                let r = i as u32 / cols;
                let c = i as u32 % cols;
                let ox = gap + c * (cell + gap);
                let oy = gap + r * (cell + label_h + gap);
                let thumb = if cover {
                    fit_cover(im, cell, cell)
                } else {
                    fit_contain_pad(
                        im,
                        cell,
                        cell,
                        FilterType::Lanczos3,
                        Rgba([241, 245, 249, 255]),
                        false,
                    )
                };
                overlay_alpha(&mut canvas, &thumb.to_rgba8(), ox as i32, oy as i32);
                if show_labels {
                    if let Some(font) = NOTO_FONT.as_ref() {
                        let caption = format!("{name} ({}×{})", im.width(), im.height());
                        let clipped: String =
                            caption.chars().take((cell / 7).max(8) as usize).collect();
                        draw_text_alpha(
                            &mut canvas,
                            font,
                            Rgba([30, 41, 59, 255]),
                            (ox + 2) as f32,
                            (oy + cell + 5) as f32,
                            13.0,
                            &clipped,
                        );
                    }
                }
            }
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(canvas),
                "contact-sheet",
                &format,
                quality,
                bg_opt,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"width": w, "height": h, "cells": items.len()}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "sprite-sheet-generator" => {
            let files = input
                .get("files")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if files.is_empty() {
                return Err(ToolError::field("files", "at least one image is required"));
            }
            let mut sprites: Vec<(String, DynamicImage)> = Vec::with_capacity(files.len());
            for (i, f) in files.iter().enumerate() {
                let raw = bytes(f, opts)?;
                if let Ok(im) = load_from_bytes(&raw) {
                    let fallback_name = format!("sprite-{i}");
                    let raw_name = f
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(&fallback_name);
                    let stem = raw_name.rsplit_once('.').map_or(raw_name, |(a, _)| a);
                    sprites.push((sanitize_filename(stem), im));
                }
            }
            if sprites.is_empty() {
                return Err(ToolError::field("files", "could not read image"));
            }
            let pad = u64_or(input, "padding", u64_or(input, "gap", 2)).min(64) as u32;
            let prefix = sanitize_filename(str_field(input, &["prefix"]).unwrap_or("sprite"));
            let layout = str_field(input, &["layout"]).unwrap_or("pack");

            // Compute coordinates: shelf packing (sorted by height desc) or grid
            struct Placed {
                name: String,
                x: u32,
                y: u32,
                w: u32,
                h: u32,
                img: DynamicImage,
            }
            let mut placed: Vec<Placed> = Vec::with_capacity(sprites.len());
            let (sheet_w, sheet_h) = if layout == "grid" {
                let cols = u64_or(input, "columns", 4).clamp(1, 64) as u32;
                let cell_w = sprites
                    .iter()
                    .map(|(_, im)| im.width())
                    .max()
                    .unwrap_or(1)
                    .max(1);
                let cell_h = sprites
                    .iter()
                    .map(|(_, im)| im.height())
                    .max()
                    .unwrap_or(1)
                    .max(1);
                let rows = (sprites.len() as u32).div_ceil(cols).max(1);
                let sw = cols * cell_w + (cols + 1) * pad;
                let sh = rows * cell_h + (rows + 1) * pad;
                for (i, (name, im)) in sprites.into_iter().enumerate() {
                    let r = i as u32 / cols;
                    let c = i as u32 % cols;
                    let (w, h) = im.dimensions();
                    placed.push(Placed {
                        name,
                        x: pad + c * (cell_w + pad),
                        y: pad + r * (cell_h + pad),
                        w,
                        h,
                        img: im,
                    });
                }
                (sw, sh)
            } else {
                // Shelf packing
                let total_area: u64 = sprites
                    .iter()
                    .map(|(_, im)| u64::from(im.width() + pad) * u64::from(im.height() + pad))
                    .sum();
                let max_sw = sprites.iter().map(|(_, im)| im.width()).max().unwrap_or(1);
                let target_w = u64_or(
                    input,
                    "max_width",
                    ((total_area as f64).sqrt() * 1.25).ceil() as u64,
                )
                .clamp(u64::from(max_sw + pad * 2), 8192) as u32;
                let mut ordered = sprites;
                ordered.sort_by_key(|(_, im)| std::cmp::Reverse(im.height()));
                let mut cur_x = pad;
                let mut cur_y = pad;
                let mut row_h = 0u32;
                let mut used_w = 1u32;
                for (name, im) in ordered {
                    let (w, h) = im.dimensions();
                    if cur_x + w + pad > target_w && cur_x > pad {
                        cur_x = pad;
                        cur_y = cur_y.saturating_add(row_h).saturating_add(pad);
                        row_h = 0;
                    }
                    placed.push(Placed {
                        name,
                        x: cur_x,
                        y: cur_y,
                        w,
                        h,
                        img: im,
                    });
                    used_w = used_w.max(cur_x + w + pad);
                    cur_x = cur_x.saturating_add(w).saturating_add(pad);
                    row_h = row_h.max(h);
                }
                (
                    used_w.max(1),
                    cur_y.saturating_add(row_h).saturating_add(pad).max(1),
                )
            };

            if sheet_w > 16384 || sheet_h > 16384 {
                return Err(ToolError::new(
                    ErrorCode::TooLarge,
                    "sprite sheet dimensions exceed the 16384px limit",
                ));
            }
            let mut canvas = RgbaImage::from_pixel(sheet_w, sheet_h, Rgba([0, 0, 0, 0]));
            let mut css = String::from("/* Generated by Omni Utility Sprite Sheet */\n");
            let mut frames_map = serde_json::Map::new();
            for p in &placed {
                overlay_alpha(&mut canvas, &p.img.to_rgba8(), p.x as i32, p.y as i32);
                let cls: String = p
                    .name
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                            c
                        } else {
                            '-'
                        }
                    })
                    .collect();
                css.push_str(&format!(
                    ".{prefix}-{cls} {{ width: {}px; height: {}px; background: url('sprite.png') -{}px -{}px no-repeat; }}\n",
                    p.w, p.h, p.x, p.y
                ));
                frames_map.insert(
                    p.name.clone(),
                    json!({
                        "frame": { "x": p.x, "y": p.y, "w": p.w, "h": p.h },
                        "sourceSize": { "w": p.w, "h": p.h },
                    }),
                );
            }
            let json_meta = json!({
                "meta": {
                    "image": "sprite.png",
                    "size": { "w": sheet_w, "h": sheet_h },
                    "scale": "1",
                },
                "frames": frames_map,
            });
            let json_bytes = serde_json::to_vec_pretty(&json_meta)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            let png_art = art(&DynamicImage::ImageRgba8(canvas), "sprite", "png", quality)?;
            let css_art = Artifact::new("sprite.css", "text/css", css.into_bytes());
            let json_art = Artifact::new("sprite.json", "application/json", json_bytes);
            Ok(ToolOutput {
                result: json!({
                    "width": sheet_w,
                    "height": sheet_h,
                    "cells": placed.len(),
                    "frames": json_meta["frames"],
                }),
                artifacts: vec![png_art, css_art, json_art],
                warnings: vec![],
            })
        }
        _ => Err(ToolError::new(
            ErrorCode::Internal,
            format!("unexpected compose op `{slug}`"),
        )),
    }
}

trait SaturatingSubFloor {
    fn saturating_sub_or_floor(self, rhs: f64) -> f64;
}

impl SaturatingSubFloor for f64 {
    fn saturating_sub_or_floor(self, rhs: f64) -> f64 {
        (self - rhs).max(0.0)
    }
}
