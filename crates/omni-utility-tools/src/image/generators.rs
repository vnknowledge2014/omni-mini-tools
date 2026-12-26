//! Icons/favicons, placeholders, SVG/CSS patterns, gradients, tileable noise, ASCII/Base64/pixel-art, OG & social media templates.

use super::helpers::*;
use super::transforms_bg::apply_circle_sdf;
use crate::common::*;
use image::imageops::FilterType;
use image::{DynamicImage, Rgba, RgbaImage};
use omni_utility_core::{
    sanitize_filename, Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput,
};
use serde_json::{json, Value};

fn load_icon_source(input: &Value, opts: &ExecuteOptions) -> Result<DynamicImage> {
    if let Some(svg) = str_field(input, &["svg"]) {
        return Ok(DynamicImage::ImageRgba8(render_svg_str(
            svg,
            Some(512),
            Some(512),
            None,
        )?));
    }
    load(input, opts)
}

fn prepare_icon_canvas(
    src: &DynamicImage,
    size: u32,
    padding_pct: f64,
    bg: Option<Rgba<u8>>,
    shape: &str,
) -> DynamicImage {
    let mut canvas = RgbaImage::from_pixel(size, size, bg.unwrap_or(Rgba([0, 0, 0, 0])));
    let pad = ((f64::from(size) * padding_pct.clamp(0.0, 40.0) / 100.0).round() as u32)
        .min((size / 2).saturating_sub(1));
    let inner_sz = size.saturating_sub(pad * 2).max(1);
    let fitted = fit_inside(src, inner_sz, inner_sz, FilterType::Lanczos3, false);
    let ox = (size.saturating_sub(fitted.width()) / 2) as i32;
    let oy = (size.saturating_sub(fitted.height()) / 2) as i32;
    overlay_alpha(&mut canvas, &fitted.to_rgba8(), ox, oy);
    match shape {
        "circle" => {
            let c = f64::from(size) * 0.5;
            DynamicImage::ImageRgba8(apply_circle_sdf(
                &canvas,
                c,
                c,
                c,
                0.0,
                Rgba([0, 0, 0, 0]),
                None,
            ))
        }
        "rounded" => {
            let r = f64::from(size) * 0.22;
            DynamicImage::ImageRgba8(super::transforms_bg::apply_rounded_sdf(&canvas, r, None))
        }
        _ => DynamicImage::ImageRgba8(canvas),
    }
}

pub fn social_preset(name: &str) -> (u32, u32, &'static str) {
    match name {
        "ig-post" | "instagram-post" => (1080, 1080, "Instagram post"),
        "ig-portrait" | "instagram-4-5" => (1080, 1350, "Instagram 4:5"),
        "ig-story" | "instagram-story" | "reels" => (1080, 1920, "Instagram story"),
        "fb-post" | "facebook-post" => (1200, 630, "Facebook post"),
        "fb-cover" | "facebook-cover" => (820, 312, "Facebook cover"),
        "fb-story" | "facebook-story" => (1080, 1920, "Facebook story"),
        "x-post" | "twitter-post" => (1600, 900, "X post"),
        "x-header" | "twitter-header" => (1500, 500, "X header"),
        "li-post" | "linkedin-post" => (1200, 627, "LinkedIn post"),
        "li-banner" | "linkedin-banner" => (1584, 396, "LinkedIn banner"),
        "yt-thumb" | "youtube-thumbnail" => (1280, 720, "YouTube thumbnail"),
        "yt-banner" | "youtube-banner" => (2560, 1440, "YouTube banner"),
        "tiktok" | "tiktok-cover" => (1080, 1920, "TikTok"),
        "pinterest" | "pinterest-pin" => (1000, 1500, "Pinterest pin"),
        "zalo" | "zalo-post" => (1200, 630, "Zalo"),
        "profile" | "avatar" => (512, 512, "Profile avatar"),
        "og" | "open-graph" => (1200, 630, "Open Graph"),
        _ => (1080, 1080, "Social"),
    }
}

fn pick_rgba_field(input: &Value, keys: &[&str], fallback: Rgba<u8>) -> Rgba<u8> {
    keys.iter()
        .filter_map(|k| input.get(*k).and_then(Value::as_str))
        .find_map(|s| parse_color(s, 255))
        .unwrap_or(fallback)
}

fn pick_svg_color(input: &Value, keys: &[&str], fallback: &str) -> String {
    keys.iter()
        .filter_map(|k| input.get(*k).and_then(Value::as_str))
        .find(|s| parse_color(s, 255).is_some())
        .map_or_else(|| sanitize_svg_color(fallback), sanitize_svg_color)
}

fn parse_stops(input: &Value, default_from: &str, default_to: &str) -> Vec<(Rgba<u8>, f64)> {
    if let Some(arr) = input
        .get("stops")
        .or_else(|| input.get("colors"))
        .and_then(Value::as_array)
    {
        let parsed: Vec<(Rgba<u8>, Option<f64>)> = arr
            .iter()
            .filter_map(|v| {
                if let Some(s) = v.as_str() {
                    parse_color(s, 255).map(|c| (c, None))
                } else {
                    let col = v
                        .get("color")
                        .and_then(Value::as_str)
                        .and_then(|s| parse_color(s, 255))?;
                    let pos = v
                        .get("pos")
                        .or_else(|| v.get("position"))
                        .and_then(Value::as_f64);
                    Some((col, pos))
                }
            })
            .collect();
        if parsed.len() >= 2 {
            let n = parsed.len() - 1;
            return parsed
                .into_iter()
                .enumerate()
                .map(|(i, (c, p))| (c, p.unwrap_or_else(|| i as f64 / n as f64).clamp(0.0, 1.0)))
                .collect();
        }
    }
    let fb1 = parse_color(default_from, 255).unwrap_or(Rgba([15, 118, 110, 255]));
    let fb2 = parse_color(default_to, 255).unwrap_or(Rgba([245, 158, 11, 255]));
    let c1 = pick_rgba_field(input, &["from", "color"], fb1);
    let c2 = pick_rgba_field(input, &["to", "color2"], fb2);
    if let Some(via) = str_field(input, &["via", "color3"]).and_then(|s| parse_color(s, 255)) {
        vec![(c1, 0.0), (via, 0.5), (c2, 1.0)]
    } else {
        vec![(c1, 0.0), (c2, 1.0)]
    }
}

fn sample_stops(stops: &[(Rgba<u8>, f64)], t: f64) -> Rgba<u8> {
    let t = t.clamp(0.0, 1.0);
    if stops.is_empty() {
        return Rgba([0, 0, 0, 255]);
    }
    if t <= stops[0].1 {
        return stops[0].0;
    }
    for win in stops.windows(2) {
        let (c0, p0) = win[0];
        let (c1, p1) = win[1];
        if t <= p1 {
            let local = if (p1 - p0).abs() < 1e-6 {
                0.0
            } else {
                (t - p0) / (p1 - p0)
            };
            return Rgba([
                blend_scalar(c0[0], c1[0], local),
                blend_scalar(c0[1], c1[1], local),
                blend_scalar(c0[2], c1[2], local),
                255,
            ]);
        }
    }
    stops.last().unwrap().0
}

struct SvgPatternOpts<'a> {
    w: u32,
    h: u32,
    cell: u64,
    sw: f64,
    fg: &'a str,
    bg_opt: Option<&'a str>,
    opacity: f64,
}

fn build_svg_pattern(kind: &str, opts: SvgPatternOpts<'_>) -> (&'static str, String) {
    let SvgPatternOpts {
        w,
        h,
        cell,
        sw,
        fg,
        bg_opt,
        opacity,
    } = opts;
    let s = cell as f64;
    let half = s * 0.5;
    let qtr = s * 0.25;
    let tqtr = s * 0.75;
    let (canonical, def_body) = match kind.to_ascii_lowercase().as_str() {
        "dots" | "dot" => (
            "dots",
            format!(
                r##"<circle cx="{half:.1}" cy="{half:.1}" r="{r:.1}" fill="{fg}" fill-opacity="{opacity:.2}"/>"##,
                r = (s * 0.16).max(1.5)
            ),
        ),
        "polka" | "dots-offset" => (
            "polka",
            format!(
                r##"<circle cx="{qtr:.1}" cy="{qtr:.1}" r="{r:.1}" fill="{fg}" fill-opacity="{opacity:.2}"/><circle cx="{tqtr:.1}" cy="{tqtr:.1}" r="{r:.1}" fill="{fg}" fill-opacity="{opacity:.2}"/>"##,
                r = (s * 0.14).max(1.5)
            ),
        ),
        "grid" => (
            "grid",
            format!(
                r##"<path d="M {s:.1} 0 L 0 0 0 {s:.1}" fill="none" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/>"##
            ),
        ),
        "diagonal" | "stripes" => (
            "diagonal",
            format!(
                r##"<path d="M-4,4 l8,-8 M0,{s:.1} l{s:.1},-{s:.1} M{s2:.1},{s:.1} l8,-8" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/>"##,
                s2 = s - 4.0
            ),
        ),
        "stripes-h" => (
            "stripes-h",
            format!(
                r##"<rect x="0" y="0" width="{s:.1}" height="{half:.1}" fill="{fg}" fill-opacity="{opacity:.2}"/>"##
            ),
        ),
        "stripes-v" => (
            "stripes-v",
            format!(
                r##"<rect x="0" y="0" width="{half:.1}" height="{s:.1}" fill="{fg}" fill-opacity="{opacity:.2}"/>"##
            ),
        ),
        "checker" | "checkerboard" => (
            "checker",
            format!(
                r##"<rect x="0" y="0" width="{half:.1}" height="{half:.1}" fill="{fg}" fill-opacity="{opacity:.2}"/><rect x="{half:.1}" y="{half:.1}" width="{half:.1}" height="{half:.1}" fill="{fg}" fill-opacity="{opacity:.2}"/>"##
            ),
        ),
        "chevron" | "zigzag" => (
            "zigzag",
            format!(
                r##"<path d="M 0 {half:.1} L {half:.1} 0 L {s:.1} {half:.1}" fill="none" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/>"##
            ),
        ),
        "waves" => (
            "waves",
            format!(
                r##"<path d="M 0 {half:.1} Q {qtr:.1} {qtr:.1} {half:.1} {half:.1} T {s:.1} {half:.1}" fill="none" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/>"##
            ),
        ),
        "hex" | "hexagon" => (
            "hex",
            format!(
                r##"<polygon points="{half:.1},2 {s_pad:.1},{qtr:.1} {s_pad:.1},{tqtr:.1} {half:.1},{s2:.1} 2,{tqtr:.1} 2,{qtr:.1}" fill="none" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/>"##,
                s_pad = s - 2.0,
                s2 = s - 2.0
            ),
        ),
        "triangles" => (
            "triangles",
            format!(
                r##"<polygon points="{half:.1},2 {s2:.1},{s2:.1} 2,{s2:.1}" fill="none" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/>"##,
                s2 = s - 2.0
            ),
        ),
        "diamonds" => (
            "diamonds",
            format!(
                r##"<polygon points="{half:.1},2 {s2:.1},{half:.1} {half:.1},{s2:.1} 2,{half:.1}" fill="none" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/>"##,
                s2 = s - 2.0
            ),
        ),
        "cross" | "plus" => (
            "cross",
            format!(
                r##"<path d="M {half:.1} {qtr:.1} V {tqtr:.1} M {qtr:.1} {half:.1} H {tqtr:.1}" stroke="{fg}" stroke-width="{sw:.1}" stroke-linecap="round" stroke-opacity="{opacity:.2}"/>"##
            ),
        ),
        "circles" => (
            "circles",
            format!(
                r##"<circle cx="{half:.1}" cy="{half:.1}" r="{r1:.1}" fill="none" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/><circle cx="{half:.1}" cy="{half:.1}" r="{r2:.1}" fill="none" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/>"##,
                r1 = s * 0.42,
                r2 = s * 0.22
            ),
        ),
        "brick" => (
            "brick",
            format!(
                r##"<path d="M 0 {half:.1} H {s:.1} M {half:.1} 0 V {half:.1} M 0 {half:.1} V {s:.1}" fill="none" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/>"##
            ),
        ),
        "confetti" => (
            "confetti",
            format!(
                r##"<circle cx="{qtr:.1}" cy="{qtr:.1}" r="2.5" fill="{fg}" fill-opacity="{opacity:.2}"/><rect x="{tqtr:.1}" y="{qtr:.1}" width="5" height="3" transform="rotate(35 {tqtr:.1} {qtr:.1})" fill="{fg}" fill-opacity="{opacity:.2}"/><rect x="{qtr:.1}" y="{tqtr:.1}" width="6" height="2.5" transform="rotate(-25 {qtr:.1} {tqtr:.1})" fill="{fg}" fill-opacity="{opacity:.2}"/>"##
            ),
        ),
        "circuit" => (
            "circuit",
            format!(
                r##"<path d="M 0 {half:.1} H {qtr:.1} L {half:.1} {qtr:.1} H {s:.1}" fill="none" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/><circle cx="{qtr:.1}" cy="{half:.1}" r="2.5" fill="{fg}" fill-opacity="{opacity:.2}"/><circle cx="{half:.1}" cy="{qtr:.1}" r="2.5" fill="{fg}" fill-opacity="{opacity:.2}"/>"##
            ),
        ),
        _ => (
            "dots-diagonal",
            format!(
                r##"<circle cx="{qtr:.1}" cy="{qtr:.1}" r="3.5" fill="{fg}" fill-opacity="{opacity:.2}"/><path d="M0 {half:.1} L{half:.1} 0 M{half:.1} {s:.1} L{s:.1} {half:.1}" stroke="{fg}" stroke-width="{sw:.1}" stroke-opacity="{opacity:.2}"/>"##
            ),
        ),
    };
    let bg_rect = match bg_opt {
        Some(bg) => format!(r##"<rect width="{w}" height="{h}" fill="{bg}"/>"##),
        None => String::new(),
    };
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs><pattern id="p" width="{cell}" height="{cell}" patternUnits="userSpaceOnUse">{def_body}</pattern></defs>{bg_rect}<rect width="{w}" height="{h}" fill="url(#p)"/></svg>"##
    );
    (canonical, svg)
}

pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let format = input_format(input, "png");
    let quality = input_quality(input, 85);
    let lossless = input_lossless(input);
    let custom_bg = str_field(input, &["background", "bg"]).and_then(|s| parse_color(s, 255));

    match slug {
        "favicon-generator" | "app-icon-generator" | "image-to-ico" | "text-favicon-generator" => {
            let padding_pct = f64_or(input, "padding", 0.0).clamp(0.0, 40.0);
            let shape =
                str_field(input, &["shape"]).unwrap_or(if slug == "text-favicon-generator" {
                    "rounded"
                } else {
                    "square"
                });

            if slug == "image-to-ico" {
                let base = load_icon_source(input, opts)?;
                let sizes: Vec<u32> = input
                    .get("sizes")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_u64)
                            .map(|v| v.clamp(1, 256) as u32)
                            .collect()
                    })
                    .filter(|v: &Vec<u32>| !v.is_empty())
                    .unwrap_or_else(|| vec![16, 32, 48, 64]);
                let prepped = prepare_icon_canvas(&base, 256, padding_pct, custom_bg, shape);
                let ico_bytes = encode_multi_ico(&prepped, &sizes)?;
                let fname =
                    sanitize_filename(str_field(input, &["filename"]).unwrap_or("favicon.ico"));
                let fname = if fname.ends_with(".ico") {
                    fname
                } else {
                    format!("{fname}.ico")
                };
                return Ok(ToolOutput {
                    result: json!({"sizes": sizes, "bytes": ico_bytes.len()}),
                    artifacts: vec![Artifact::new(fname, "image/x-icon", ico_bytes)],
                    warnings: vec![],
                });
            }

            if slug == "app-icon-generator" {
                let base = load_icon_source(input, opts)?;
                let ios_bg = custom_bg.unwrap_or(Rgba([255, 255, 255, 255]));
                let ios_sizes: [(&str, u32, &str, &str); 13] = [
                    ("icon-20x20@1x.png", 20, "iphone", "20x20"),
                    ("icon-20x20@2x.png", 40, "iphone", "20x20"),
                    ("icon-20x20@3x.png", 60, "iphone", "20x20"),
                    ("icon-29x29@2x.png", 58, "iphone", "29x29"),
                    ("icon-29x29@3x.png", 87, "iphone", "29x29"),
                    ("icon-40x40@2x.png", 80, "iphone", "40x40"),
                    ("icon-60x60@2x.png", 120, "iphone", "60x60"),
                    ("icon-60x60@3x.png", 180, "iphone", "60x60"),
                    ("icon-29x29@1x.png", 29, "ipad", "29x29"),
                    ("icon-76x76@1x.png", 76, "ipad", "76x76"),
                    ("icon-76x76@2x.png", 152, "ipad", "76x76"),
                    ("icon-83.5x83.5@2x.png", 167, "ipad", "83.5x83.5"),
                    ("icon-1024x1024.png", 1024, "ios-marketing", "1024x1024"),
                ];
                let mut zip_entries: Vec<(String, Vec<u8>)> = Vec::new();
                let mut contents_images = Vec::new();
                let mut artifacts = Vec::new();

                for (fname, sz, idiom, pt) in ios_sizes {
                    let im = prepare_icon_canvas(&base, sz, padding_pct, Some(ios_bg), "square");
                    let a = art(&im, fname.trim_end_matches(".png"), "png", quality)?;
                    if matches!(sz, 180 | 1024) {
                        artifacts.push(a.clone());
                    }
                    zip_entries.push((format!("ios/AppIcon.appiconset/{fname}"), a.bytes));
                    contents_images.push(json!({
                        "filename": fname,
                        "idiom": idiom,
                        "scale": if fname.contains("@3x") { "3x" } else if fname.contains("@2x") { "2x" } else { "1x" },
                        "size": pt,
                    }));
                }
                let contents_json = serde_json::to_vec_pretty(&json!({
                    "images": contents_images,
                    "info": { "author": "omni-utility", "version": 1 }
                }))
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                zip_entries.push((
                    "ios/AppIcon.appiconset/Contents.json".to_owned(),
                    contents_json.clone(),
                ));

                let android_sizes = [
                    ("mipmap-mdpi", 48u32),
                    ("mipmap-hdpi", 72),
                    ("mipmap-xhdpi", 96),
                    ("mipmap-xxhdpi", 144),
                    ("mipmap-xxxhdpi", 192),
                ];
                for (dir, sz) in android_sizes {
                    let im = prepare_icon_canvas(&base, sz, padding_pct, custom_bg, shape);
                    let a = art(&im, &format!("android-{sz}"), "png", quality)?;
                    if sz == 192 {
                        artifacts.push(Artifact::new(
                            "icon-192x192.png",
                            "image/png",
                            a.bytes.clone(),
                        ));
                    }
                    zip_entries.push((format!("android/{dir}/ic_launcher.png"), a.bytes));
                }
                let play = prepare_icon_canvas(&base, 512, padding_pct, custom_bg, "square");
                let play_art = art(&play, "icon-512x512", "png", quality)?;
                zip_entries.push((
                    "android/playstore-512.png".to_owned(),
                    play_art.bytes.clone(),
                ));
                artifacts.push(play_art);
                artifacts.push(Artifact::new(
                    "Contents.json",
                    "application/json",
                    contents_json,
                ));
                artifacts.push(make_zip_artifact("app-icons.zip", &zip_entries)?);

                return Ok(ToolOutput {
                    result: json!({
                        "ios_sizes": ios_sizes.iter().map(|(_, s, _, _)| *s).collect::<Vec<_>>(),
                        "android_sizes": [48, 72, 96, 144, 192, 512],
                        "count": artifacts.len(),
                    }),
                    artifacts,
                    warnings: vec![],
                });
            }

            // favicon-generator or text-favicon-generator
            let base = if slug == "text-favicon-generator" {
                let txt = str_field(input, &["text", "letter"]).unwrap_or("C");
                let esc = html_escape(txt);
                let fg = sanitize_svg_color(str_field(input, &["color"]).unwrap_or("#ffffff"));
                let bg1 = sanitize_svg_color(
                    str_field(input, &["background", "bg", "from"]).unwrap_or("#0f766e"),
                );
                let bg2 = str_field(input, &["color2", "to"]).map(sanitize_svg_color);
                let font_fam = if str_field(input, &["font"]) == Some("mono") {
                    "Noto Sans Mono"
                } else {
                    "Noto Sans"
                };
                let char_cnt = txt.chars().count().max(1);
                let font_sz = match char_cnt {
                    1 => 290,
                    2 => 210,
                    _ => 150,
                };
                let rx = match shape {
                    "circle" => 256,
                    "square" => 0,
                    _ => 104,
                };
                let fill_def = match bg2 {
                    Some(ref c2) => format!(
                        r##"<defs><linearGradient id="fg" x1="0%" y1="0%" x2="100%" y2="100%"><stop offset="0%" stop-color="{bg1}"/><stop offset="100%" stop-color="{c2}"/></linearGradient></defs>"##
                    ),
                    None => String::new(),
                };
                let bg_attr = if bg2.is_some() { "url(#fg)" } else { &bg1 };
                let text_y = 256.0 + f64::from(font_sz) * 0.35;
                let svg = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">{fill_def}<rect width="512" height="512" rx="{rx}" fill="{bg_attr}"/><text x="256" y="{text_y:.1}" text-anchor="middle" font-family="{font_fam}" font-weight="bold" font-size="{font_sz}" fill="{fg}">{esc}</text></svg>"##
                );
                DynamicImage::ImageRgba8(render_svg_str(&svg, Some(512), Some(512), None)?)
            } else {
                load_icon_source(input, opts)?
            };

            let mut artifacts = Vec::new();
            let mut zip_entries: Vec<(String, Vec<u8>)> = Vec::new();
            for size in [16u32, 32, 48, 64, 180, 192, 512] {
                let im = prepare_icon_canvas(&base, size, padding_pct, custom_bg, shape);
                let fname = match size {
                    180 => "apple-touch-icon".to_owned(),
                    192 => "android-chrome-192x192".to_owned(),
                    512 => "android-chrome-512x512".to_owned(),
                    _ => format!("icon-{size}x{size}"),
                };
                let a = art(&im, &fname, "png", quality)?;
                zip_entries.push((a.filename.clone(), a.bytes.clone()));
                artifacts.push(a);
            }
            let ico_src = prepare_icon_canvas(&base, 256, padding_pct, custom_bg, shape);
            let ico_bytes = encode_multi_ico(&ico_src, &[16, 32, 48])?;
            zip_entries.push(("favicon.ico".to_owned(), ico_bytes.clone()));
            artifacts.push(Artifact::new("favicon.ico", "image/x-icon", ico_bytes));

            let app_name = str_field(input, &["app_name", "name"]).unwrap_or("Omni Utility App");
            let manifest = serde_json::to_vec_pretty(&json!({
                "name": app_name,
                "short_name": app_name,
                "icons": [
                    { "src": "/android-chrome-192x192.png", "sizes": "192x192", "type": "image/png" },
                    { "src": "/android-chrome-512x512.png", "sizes": "512x512", "type": "image/png" }
                ],
                "theme_color": str_field(input, &["background", "bg"]).unwrap_or("#0f766e"),
                "background_color": "#ffffff",
                "display": "standalone",
            }))
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            zip_entries.push(("site.webmanifest".to_owned(), manifest.clone()));
            artifacts.push(Artifact::new(
                "site.webmanifest",
                "application/manifest+json",
                manifest,
            ));
            artifacts.push(make_zip_artifact("favicon.zip", &zip_entries)?);

            let html = r#"<link rel="icon" href="/favicon.ico" sizes="any">
<link rel="icon" type="image/png" sizes="32x32" href="/icon-32x32.png">
<link rel="icon" type="image/png" sizes="16x16" href="/icon-16x16.png">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="manifest" href="/site.webmanifest">"#;
            Ok(ToolOutput {
                result: json!({
                    "sizes": [16, 32, 48, 64, 180, 192, 512],
                    "ico_sizes": [16, 32, 48],
                    "count": artifacts.len(),
                    "html": html,
                }),
                artifacts,
                warnings: vec![],
            })
        }
        "placeholder-image-generator" => {
            let (w, h) = dims_nonzero(input, (800, 600));
            let bg_col =
                sanitize_svg_color(str_field(input, &["background", "bg"]).unwrap_or("#e5e7eb"));
            let fg_col =
                sanitize_svg_color(str_field(input, &["color", "fg"]).unwrap_or("#374151"));
            let label = str_field(input, &["text", "label"])
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("{w} × {h}"));
            let esc = html_escape(&label);
            let font_sz = ((w.min(h) as f64) * 0.14).clamp(14.0, 180.0);
            let ty = f64::from(h) * 0.5 + font_sz * 0.35;
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="{bg_col}"/><text x="{tx:.1}" y="{ty:.1}" text-anchor="middle" font-family="Noto Sans" font-weight="bold" font-size="{font_sz:.1}" fill="{fg_col}">{esc}</text></svg>"##,
                tx = f64::from(w) * 0.5
            );
            let rgba = render_svg_str(&svg, Some(w), Some(h), None)?;
            let raster_fmt = if format == "svg" {
                "png"
            } else {
                format.as_str()
            };
            let raster_art = art_with_options(
                &DynamicImage::ImageRgba8(rgba),
                "placeholder",
                raster_fmt,
                quality,
                custom_bg,
                lossless,
                false,
            )?;
            let svg_bytes = svg.into_bytes();
            let svg_b64 = b64(&svg_bytes);
            let data_uri = format!("data:image/svg+xml;base64,{svg_b64}");
            let svg_art = Artifact::new("placeholder.svg", "image/svg+xml", svg_bytes);
            let artifacts = if format == "svg" {
                vec![svg_art, raster_art]
            } else {
                vec![raster_art, svg_art]
            };
            Ok(ToolOutput {
                result: json!({
                    "width": w,
                    "height": h,
                    "data_uri": data_uri,
                    "html": format!("<img src=\"{data_uri}\" width=\"{w}\" height=\"{h}\" alt=\"{esc}\"/>"),
                }),
                artifacts,
                warnings: vec![],
            })
        }
        "svg-pattern-generator" => {
            let (w, h) = dims_nonzero(input, (800, 600));
            let c =
                sanitize_svg_color(str_field(input, &["color", "foreground"]).unwrap_or("#0f766e"));
            let bg_str = str_field(input, &["background", "bg"]).map(sanitize_svg_color);
            let size = u64_or(input, "size", 40).clamp(4, 512);
            let sw = f64_or(input, "stroke_width", 2.0).clamp(0.5, 24.0);
            let opacity = f64_or(input, "opacity", 1.0).clamp(0.05, 1.0);
            let kind = str_field(input, &["type", "style", "pattern"]).unwrap_or("dots-diagonal");
            let (canonical, svg) = build_svg_pattern(
                kind,
                SvgPatternOpts {
                    w,
                    h,
                    cell: size,
                    sw,
                    fg: &c,
                    bg_opt: bg_str.as_deref(),
                    opacity,
                },
            );
            let png = render_svg_str(&svg, Some(w), Some(h), None)?;
            let png_art = art(&DynamicImage::ImageRgba8(png), "pattern", "png", quality)?;
            let svg_bytes = svg.into_bytes();
            let data_uri = format!("data:image/svg+xml;base64,{}", b64(&svg_bytes));
            Ok(ToolOutput {
                result: json!({
                    "pattern": canonical,
                    "width": w,
                    "height": h,
                    "size": size,
                    "css": format!("background-image: url(\"{data_uri}\"); background-repeat: repeat;"),
                }),
                artifacts: vec![
                    Artifact::new("pattern.svg", "image/svg+xml", svg_bytes),
                    png_art,
                ],
                warnings: vec![],
            })
        }
        "css-pattern-background" => {
            let s1 = pick_svg_color(input, &["from", "color"], "#0f766e");
            let s2 = pick_svg_color(input, &["to", "color2", "background", "bg"], "#ffffff");
            let size = u64_or(input, "size", 24).clamp(4, 256);
            let half = (size / 2).max(2);
            let angle = f64_or(input, "angle", 45.0);
            let sw = u64_or(input, "thickness", 2).clamp(1, half);
            let kind = str_field(input, &["type", "style", "pattern"]).unwrap_or("stripes");
            let (canonical, bg_css) = match kind.to_ascii_lowercase().as_str() {
                "dots" => (
                    "dots",
                    format!("background-color: {s2}; background-image: radial-gradient({s1} {sw}px, transparent {sw}px); background-size: {size}px {size}px;"),
                ),
                "polka" => (
                    "polka",
                    format!("background-color: {s2}; background-image: radial-gradient({s1} {sw}px, transparent {sw}px), radial-gradient({s1} {sw}px, {s2} {sw}px); background-size: {size}px {size}px; background-position: 0 0, {half}px {half}px;"),
                ),
                "checker" | "checkerboard" => (
                    "checker",
                    format!("background-color: {s2}; background-image: linear-gradient(45deg, {s1} 25%, transparent 25%), linear-gradient(-45deg, {s1} 25%, transparent 25%), linear-gradient(45deg, transparent 75%, {s1} 75%), linear-gradient(-45deg, transparent 75%, {s1} 75%); background-size: {size}px {size}px; background-position: 0 0, 0 {half}px, {half}px -{half}px, -{half}px 0;"),
                ),
                "grid" => (
                    "grid",
                    format!("background-color: {s2}; background-image: linear-gradient(to right, {s1} {sw}px, transparent {sw}px), linear-gradient(to bottom, {s1} {sw}px, transparent {sw}px); background-size: {size}px {size}px;"),
                ),
                "zigzag" | "chevron" => (
                    "zigzag",
                    format!("background-color: {s2}; background-image: linear-gradient(135deg, {s1} 25%, transparent 25%), linear-gradient(225deg, {s1} 25%, transparent 25%), linear-gradient(45deg, {s1} 25%, transparent 25%), linear-gradient(315deg, {s1} 25%, {s2} 25%); background-position: {half}px 0, {half}px 0, 0 0, 0 0; background-size: {size}px {size}px;"),
                ),
                "diagonal-grid" | "crosshatch" => (
                    "crosshatch",
                    format!("background-color: {s2}; background-image: repeating-linear-gradient(45deg, {s1} 0 {sw}px, transparent {sw}px {half}px), repeating-linear-gradient(-45deg, {s1} 0 {sw}px, transparent {sw}px {half}px);"),
                ),
                "isometric" => (
                    "isometric",
                    format!("background-color: {s2}; background-image: linear-gradient(30deg, {s1} 12%, transparent 12.5%, transparent 87%, {s1} 87.5%, {s1}), linear-gradient(150deg, {s1} 12%, transparent 12.5%, transparent 87%, {s1} 87.5%, {s1}); background-size: {size}px {h2}px;", h2 = size * 7 / 4),
                ),
                "gingham" => (
                    "gingham",
                    format!("background-color: {s2}; background-image: repeating-linear-gradient(90deg, {s1} 0 {half}px, transparent {half}px {size}px), repeating-linear-gradient(0deg, {s1} 0 {half}px, transparent {half}px {size}px);"),
                ),
                "carbon" => (
                    "carbon",
                    format!("background-color: {s2}; background-image: radial-gradient({s1} 15%, transparent 16%), radial-gradient({s1} 15%, transparent 16%); background-size: {size}px {size}px; background-position: 0 0, {half}px {half}px;"),
                ),
                "conic-rays" => (
                    "conic-rays",
                    format!("background: repeating-conic-gradient(from {angle}deg, {s1} 0deg 15deg, {s2} 15deg 30deg);"),
                ),
                _ => (
                    "stripes",
                    format!("background: repeating-linear-gradient({angle}deg, {s1} 0 {half}px, {s2} {half}px {size}px);"),
                ),
            };
            let css = format!(".pattern {{ {bg_css} }}");
            Ok(ToolOutput::json(json!({
                "pattern": canonical,
                "css": css,
                "background_css": bg_css,
                "size": size,
            })))
        }
        "mesh-gradient-generator" => {
            let (w, h) = dims_nonzero(input, (800, 600));
            let preset_colors: Option<[&str; 4]> = match str_field(input, &["preset"]).unwrap_or("")
            {
                "aurora" => Some(["#0f172a", "#06b6d4", "#10b981", "#8b5cf6"]),
                "sunset" => Some(["#f97316", "#ec4899", "#8b5cf6", "#fde047"]),
                "ocean" => Some(["#0c4a6e", "#0284c7", "#2dd4bf", "#38bdf8"]),
                "candy" => Some(["#f472b6", "#c084fc", "#60a5fa", "#fef08a"]),
                _ => None,
            };
            let mut cols: Vec<Rgba<u8>> = input
                .get("colors")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .filter_map(|s| parse_color(s, 255))
                        .collect()
                })
                .unwrap_or_default();
            if cols.len() < 2 {
                if let Some(p) = preset_colors {
                    cols = p.iter().filter_map(|s| parse_color(s, 255)).collect();
                } else {
                    cols = vec![
                        pick_rgba_field(input, &["from", "color"], Rgba([15, 118, 110, 255])),
                        pick_rgba_field(input, &["to", "color2"], Rgba([245, 158, 11, 255])),
                        pick_rgba_field(input, &["color3", "via"], Rgba([59, 130, 246, 255])),
                        pick_rgba_field(input, &["color4"], Rgba([236, 72, 153, 255])),
                    ];
                }
            }
            let seed = u64_or(input, "seed", 42);
            let softness = f64_or(input, "softness", 0.7).clamp(0.15, 2.0);
            let grain = f64_or(input, "grain", 0.03).clamp(0.0, 0.35);

            // Generate deterministic control points across canvas
            let mut st = seed.wrapping_add(1);
            let mut next_f = || {
                st = st
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ((st >> 40) as f64) / ((1u64 << 24) as f64)
            };
            let pts: Vec<(f64, f64, Rgba<u8>)> = cols
                .iter()
                .enumerate()
                .map(|(i, &c)| {
                    let bx = match i % 4 {
                        0 => 0.15,
                        1 => 0.85,
                        2 => 0.2,
                        _ => 0.8,
                    };
                    let by = match i % 4 {
                        0 | 1 => 0.2,
                        _ => 0.82,
                    };
                    let px = (bx + (next_f() - 0.5) * 0.3).clamp(0.05, 0.95);
                    let py = (by + (next_f() - 0.5) * 0.3).clamp(0.05, 0.95);
                    (px, py, c)
                })
                .collect();

            let mut img = RgbaImage::new(w, h);
            let sigma2 = softness * softness * 0.55;
            for (x, y, p) in img.enumerate_pixels_mut() {
                let u = f64::from(x) / f64::from(w.max(1));
                let v = f64::from(y) / f64::from(h.max(1));
                let mut sum_w = 1e-6_f64;
                let mut sr = 0.0_f64;
                let mut sg = 0.0_f64;
                let mut sb = 0.0_f64;
                for &(px, py, c) in &pts {
                    let d2 = (u - px) * (u - px) + (v - py) * (v - py);
                    let weight = (-d2 / sigma2).exp() + 0.02 / (d2 + 0.04);
                    sum_w += weight;
                    sr += f64::from(c[0]) * weight;
                    sg += f64::from(c[1]) * weight;
                    sb += f64::from(c[2]) * weight;
                }
                let mut r = sr / sum_w;
                let mut g = sg / sum_w;
                let mut b = sb / sum_w;
                if grain > 0.0 {
                    let mut z = seed
                        ^ u64::from(x).wrapping_mul(0xbf58_476d_1ce4_e5b9)
                        ^ u64::from(y).wrapping_mul(0x94d0_49bb_1331_11eb);
                    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                    let n = (((z >> 32) & 0xff) as f64 / 255.0 - 0.5) * 255.0 * grain;
                    r += n;
                    g += n;
                    b += n;
                }
                *p = Rgba([
                    r.round().clamp(0.0, 255.0) as u8,
                    g.round().clamp(0.0, 255.0) as u8,
                    b.round().clamp(0.0, 255.0) as u8,
                    255,
                ]);
            }
            let css_layers: String = pts
                .iter()
                .map(|(px, py, c)| {
                    format!(
                        "radial-gradient(at {}% {}%, {} 0px, transparent 55%)",
                        (px * 100.0).round() as u32,
                        (py * 100.0).round() as u32,
                        rgba_hex(*c)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            let base_hex = rgba_hex(cols[0]);
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(img),
                "mesh-gradient",
                &format,
                quality,
                custom_bg,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({
                    "width": w,
                    "height": h,
                    "css": format!("background-color: {base_hex}; background-image: {css_layers};"),
                }),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "gradient-wallpaper-generator" => {
            let (w, h) = dims_nonzero(input, (800, 600));
            let kind = str_field(input, &["type", "kind"]).unwrap_or("linear");
            let angle = f64_or(input, "angle", 135.0);
            let stops = parse_stops(input, "#0f766e", "#f59e0b");
            let cx = f64_or(input, "cx", 0.5).clamp(0.0, 1.0);
            let cy = f64_or(input, "cy", 0.5).clamp(0.0, 1.0);
            let mut img = RgbaImage::new(w, h);
            let rad = (angle - 90.0).to_radians();
            let dir_x = rad.cos();
            let dir_y = rad.sin();
            let half_span = (0.5 * dir_x.abs() + 0.5 * dir_y.abs()).max(1e-5);

            for (x, y, p) in img.enumerate_pixels_mut() {
                let u = f64::from(x) / f64::from(w.max(1));
                let v = f64::from(y) / f64::from(h.max(1));
                let t = match kind {
                    "radial" => {
                        let d = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt()
                            / std::f64::consts::FRAC_1_SQRT_2;
                        d.clamp(0.0, 1.0)
                    }
                    "conic" => {
                        let a = (v - cy).atan2(u - cx).to_degrees() - angle + 90.0;
                        a.rem_euclid(360.0) / 360.0
                    }
                    _ => {
                        let proj = (u - 0.5) * dir_x + (v - 0.5) * dir_y;
                        (proj / (half_span * 2.0) + 0.5).clamp(0.0, 1.0)
                    }
                };
                *p = sample_stops(&stops, t);
            }
            let stops_css: String = stops
                .iter()
                .map(|(c, pos)| format!("{} {}%", rgba_hex(*c), (pos * 100.0).round() as u32))
                .collect::<Vec<_>>()
                .join(", ");
            let css = match kind {
                "radial" => format!(
                    "background: radial-gradient(circle at {}% {}%, {stops_css});",
                    (cx * 100.0).round(),
                    (cy * 100.0).round()
                ),
                "conic" => format!(
                    "background: conic-gradient(from {angle}deg at {}% {}%, {stops_css});",
                    (cx * 100.0).round(),
                    (cy * 100.0).round()
                ),
                _ => format!("background: linear-gradient({angle}deg, {stops_css});"),
            };
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(img),
                "gradient",
                &format,
                quality,
                custom_bg,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"width": w, "height": h, "type": kind, "css": css}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "noise-texture-generator" => {
            let (w, h) = dims_nonzero(input, (256, 256));
            let intensity = f64_or(input, "intensity", 32.0).clamp(1.0, 128.0);
            let opacity = f64_or(input, "opacity", 0.35).clamp(0.05, 1.0);
            let seed = u64_or(input, "seed", 0x9e37_79b9_7f4a_7c15);
            let scale = u64_or(input, "scale", 1).clamp(1, 8) as u32;
            let color_noise = str_field(input, &["mode", "style"]) == Some("color")
                || bool_or(input, "color_noise", false);
            let transparent = bool_or(input, "transparent", true);
            let base_col = custom_bg.unwrap_or(Rgba([128, 128, 128, 255]));
            let mut img = RgbaImage::new(w, h);
            let tw = (w / scale).max(1);
            let th = (h / scale).max(1);

            for (x, y, p) in img.enumerate_pixels_mut() {
                let bx = (x / scale) % tw;
                let by = (y / scale) % th;
                let mut z = seed
                    ^ (u64::from(bx).wrapping_mul(0xbf58_476d_1ce4_e5b9))
                    ^ (u64::from(by).wrapping_mul(0x94d0_49bb_1331_11eb));
                let mut next_byte = || {
                    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                    z ^= z >> 27;
                    ((z & 0xff) as f64 / 255.0) * 2.0 - 1.0
                };
                if transparent {
                    let n1 = next_byte();
                    let a = ((n1.abs() * intensity / 128.0 * opacity) * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    if color_noise {
                        let r = (128.0 + n1 * intensity).round().clamp(0.0, 255.0) as u8;
                        let g = (128.0 + next_byte() * intensity).round().clamp(0.0, 255.0) as u8;
                        let b = (128.0 + next_byte() * intensity).round().clamp(0.0, 255.0) as u8;
                        *p = Rgba([r, g, b, a]);
                    } else {
                        let v = if n1 >= 0.0 { 255 } else { 0 };
                        *p = Rgba([v, v, v, a]);
                    }
                } else {
                    let dr = next_byte() * intensity;
                    let dg = if color_noise {
                        next_byte() * intensity
                    } else {
                        dr
                    };
                    let db = if color_noise {
                        next_byte() * intensity
                    } else {
                        dr
                    };
                    *p = Rgba([
                        (f64::from(base_col[0]) + dr).round().clamp(0.0, 255.0) as u8,
                        (f64::from(base_col[1]) + dg).round().clamp(0.0, 255.0) as u8,
                        (f64::from(base_col[2]) + db).round().clamp(0.0, 255.0) as u8,
                        255,
                    ]);
                }
            }
            let artifact = art(
                &DynamicImage::ImageRgba8(img),
                "noise-texture",
                "png",
                quality,
            )?;
            let data_uri = format!("data:image/png;base64,{}", b64(&artifact.bytes));
            Ok(ToolOutput {
                result: json!({
                    "width": w,
                    "height": h,
                    "transparent": transparent,
                    "css": format!("background-image: url(\"{data_uri}\"); background-repeat: repeat; mix-blend-mode: overlay;"),
                }),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "image-to-ascii" => {
            let img = load(input, opts)?;
            let cols = u64_or(input, "columns", 80).clamp(10, 400) as u32;
            let contrast = f64_or(input, "contrast", 1.0).clamp(0.5, 3.0);
            let invert = bool_or(input, "invert", false);
            let charset_name = str_field(input, &["charset"]).unwrap_or("standard");
            let chars: Vec<char> = match charset_name {
                "detailed" => {
                    "$@B%8&WM#*oahkbdpqwmZO0QLCJUYXzcvunxrjft/\\|()1{}[]?-_+~<>i!lI;:,\"^`'. "
                        .chars()
                        .collect()
                }
                "blocks" => "█▓▒░ ".chars().collect(),
                "simple" => "@#*+-. ".chars().collect(),
                "binary" => "10 ".chars().collect(),
                _ => "@%#*+=-:. ".chars().collect(),
            };
            let ratio = f64::from(img.height()) / f64::from(img.width().max(1));
            let rows = (f64::from(cols) * ratio * 0.5).max(1.0) as u32;
            let small = img
                .resize_exact(cols, rows, FilterType::Lanczos3)
                .to_rgba8();
            let mut plain = String::new();
            let mut ansi = String::new();
            let mut html = String::from("<pre style=\"font-family:monospace;line-height:1.05;background:#0f172a;color:#e2e8f0;padding:12px;\">");
            for y in 0..rows {
                for x in 0..cols {
                    let p = small.get_pixel(x, y);
                    let raw_l = (0.299 * f64::from(p[0])
                        + 0.587 * f64::from(p[1])
                        + 0.114 * f64::from(p[2]))
                        / 255.0;
                    let adj = (0.5 + (raw_l - 0.5) * contrast).clamp(0.0, 1.0);
                    let lv = if invert { 1.0 - adj } else { adj };
                    let idx =
                        ((lv * (chars.len() - 1) as f64).round() as usize).min(chars.len() - 1);
                    let ch = chars[idx];
                    plain.push(ch);
                    ansi.push_str(&format!("\x1b[38;2;{};{};{}m{ch}", p[0], p[1], p[2]));
                    let mut buf = [0u8; 4];
                    let esc_ch = html_escape(ch.encode_utf8(&mut buf));
                    html.push_str(&format!(
                        "<span style=\"color:#{:02x}{:02x}{:02x}\">{esc_ch}</span>",
                        p[0], p[1], p[2]
                    ));
                }
                plain.push('\n');
                ansi.push_str("\x1b[0m\n");
                html.push('\n');
            }
            html.push_str("</pre>");

            let mut artifacts = Vec::new();
            if bool_or(input, "export_image", false) {
                let theme_light = str_field(input, &["theme"]) == Some("light");
                let (bg_c, fg_c) = if theme_light {
                    (Rgba([255, 255, 255, 255]), Rgba([15, 23, 42, 255]))
                } else {
                    (Rgba([15, 23, 42, 255]), Rgba([226, 232, 240, 255]))
                };
                let font = MONO_FONT.as_ref().or(NOTO_FONT.as_ref());
                let fsz = 12.0_f32;
                let cw = font.map_or(7.2, |f| measure_text(f, fsz, "M").0).max(5.0);
                let pw = ((cols as f32 * cw).ceil() as u32 + 24).min(4096);
                let ph = (rows * 14 + 24).min(4096);
                let mut img_out = RgbaImage::from_pixel(pw, ph, bg_c);
                if let Some(f) = font {
                    for (ri, line) in plain.lines().enumerate() {
                        draw_text_alpha(
                            &mut img_out,
                            f,
                            fg_c,
                            12.0,
                            12.0 + ri as f32 * 14.0,
                            fsz,
                            line,
                        );
                    }
                }
                artifacts.push(art(
                    &DynamicImage::ImageRgba8(img_out),
                    "ascii",
                    "png",
                    quality,
                )?);
            }
            let color_mode = str_field(input, &["color_mode"]).unwrap_or("plain");
            Ok(ToolOutput {
                result: json!({
                    "text": plain,
                    "ansi": ansi,
                    "html": html,
                    "color_mode": color_mode,
                    "columns": cols,
                    "rows": rows,
                }),
                artifacts,
                warnings: vec![],
            })
        }
        "image-to-base64" => {
            let decode_mode =
                bool_or(input, "decode", false) || str_field(input, &["mode"]) == Some("decode");
            if decode_mode {
                let raw_b64 =
                    str_field(input, &["base64", "data_uri", "text"]).ok_or_else(|| {
                        ToolError::field("base64", "missing Base64 string or Data URI")
                    })?;
                let data = decode_base64(raw_b64)?;
                let img = load_from_bytes(&data)?;
                let artifact = art_with_options(
                    &img, "decoded", &format, quality, custom_bg, lossless, false,
                )?;
                return Ok(ToolOutput {
                    result: json!({
                        "width": img.width(),
                        "height": img.height(),
                        "bytes": data.len(),
                        "mime": artifact.mime,
                    }),
                    artifacts: vec![artifact],
                    warnings: vec![],
                });
            }
            let data = bytes(input, opts)?;
            let mime = infer::get(&data).map_or("application/octet-stream", |k| k.mime_type());
            let encoded = b64(&data);
            let data_uri = format!("data:{mime};base64,{encoded}");
            Ok(ToolOutput::json(json!({
                "base64": encoded,
                "data_uri": data_uri,
                "mime": mime,
                "bytes": data.len(),
                "html": format!("<img src=\"{data_uri}\" alt=\"image\"/>"),
                "css": format!("background-image: url(\"{data_uri}\");"),
                "markdown": format!("![image]({data_uri})"),
            })))
        }
        "pixel-art-drawer" => {
            let scale = u64_or(input, "scale", 16).clamp(1, 64) as u32;
            let mirror_x = bool_or(input, "mirror_x", false);
            let mirror_y = bool_or(input, "mirror_y", false);
            let grid_in = input.get("grid").and_then(Value::as_array).cloned();

            let color_grid: Vec<Vec<Option<Rgba<u8>>>> = if let Some(grid) = grid_in {
                grid.iter()
                    .take(256)
                    .map(|row| {
                        row.as_array()
                            .map(|cells| {
                                cells
                                    .iter()
                                    .take(256)
                                    .map(|cell| {
                                        cell.as_str()
                                            .filter(|s| {
                                                let t = s.trim();
                                                !t.is_empty()
                                                    && !t.eq_ignore_ascii_case("transparent")
                                            })
                                            .and_then(|s| parse_color(s, 255))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default()
                    })
                    .collect()
            } else if has_file_input(input) {
                let img = load(input, opts)?;
                let gsize = u64_or(input, "grid_size", 16).clamp(4, 64) as u32;
                let small = img
                    .resize_exact(gsize, gsize, FilterType::Nearest)
                    .to_rgba8();
                (0..gsize)
                    .map(|y| {
                        (0..gsize)
                            .map(|x| {
                                let p = *small.get_pixel(x, y);
                                if p[3] < 16 {
                                    None
                                } else {
                                    Some(p)
                                }
                            })
                            .collect()
                    })
                    .collect()
            } else {
                Vec::new()
            };

            let rows = color_grid.len() as u32;
            let cols = color_grid.iter().map(Vec::len).max().unwrap_or(0) as u32;
            let w = cols.max(1) * scale;
            let h = rows.max(1) * scale;
            let mut img = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
            let mut svg_rects = String::new();

            for (y, row) in color_grid.iter().enumerate() {
                for (x, cell) in row.iter().enumerate() {
                    let col = if let Some(c) = cell {
                        Some(*c)
                    } else if mirror_x {
                        let mx = (cols as usize).saturating_sub(1 + x);
                        row.get(mx).copied().flatten()
                    } else {
                        None
                    };
                    let col = col.or_else(|| {
                        if mirror_y {
                            let my = (rows as usize).saturating_sub(1 + y);
                            color_grid.get(my).and_then(|r| r.get(x)).copied().flatten()
                        } else {
                            None
                        }
                    });
                    if let Some(c) = col {
                        let px = x as u32 * scale;
                        let py = y as u32 * scale;
                        for dy in 0..scale {
                            for dx in 0..scale {
                                img.put_pixel(px + dx, py + dy, c);
                            }
                        }
                        svg_rects.push_str(&format!(
                            r##"<rect x="{px}" y="{py}" width="{scale}" height="{scale}" fill="{}"/>"##,
                            rgba_hex(c)
                        ));
                    }
                }
            }
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{svg_rects}</svg>"##
            );
            let png_art = art(&DynamicImage::ImageRgba8(img), "pixel-art", "png", quality)?;
            let svg_art = Artifact::new("pixel-art.svg", "image/svg+xml", svg.into_bytes());
            Ok(ToolOutput {
                result: json!({"width": cols * scale, "height": rows * scale, "rows": rows, "columns": cols}),
                artifacts: vec![png_art, svg_art],
                warnings: vec![],
            })
        }
        "avatar-generator" => {
            let size = u64_or(input, "size", u64_or(input, "width", 512)).clamp(64, 2048) as u32;
            let ring_w = f64_or(input, "border_width", f64_or(input, "ring_width", 12.0))
                .clamp(0.0, f64::from(size) * 0.2);
            let ring_c1 = pick_svg_color(input, &["ring_color", "border_color", "from"], "#3b82f6");
            let ring_c2 = pick_svg_color(input, &["ring_color2", "to"], "#ec4899");
            let zoom = f64_or(input, "zoom", 1.0).clamp(0.5, 4.0);
            let offset_x = f64_or(input, "offset_x", 0.0);
            let offset_y = f64_or(input, "offset_y", 0.0);

            let mut avatar_src = if has_file_input(input) {
                let img = load(input, opts)?;
                let scaled_dim = ((f64::from(size) * zoom).round() as u32).max(size);
                let fitted = fit_cover(&img, scaled_dim, scaled_dim);
                let cx = ((scaled_dim.saturating_sub(size)) as f64 * 0.5 - offset_x)
                    .round()
                    .clamp(0.0, (scaled_dim.saturating_sub(size)) as f64)
                    as u32;
                let cy = ((scaled_dim.saturating_sub(size)) as f64 * 0.5 - offset_y)
                    .round()
                    .clamp(0.0, (scaled_dim.saturating_sub(size)) as f64)
                    as u32;
                fitted.crop_imm(cx, cy, size, size).to_rgba8()
            } else {
                let initials =
                    html_escape(str_field(input, &["initials", "text", "title"]).unwrap_or("CV"));
                let bg_hex = sanitize_svg_color(
                    str_field(input, &["background", "bg"]).unwrap_or("#0f766e"),
                );
                let fg_hex = sanitize_svg_color(str_field(input, &["color"]).unwrap_or("#ffffff"));
                let fsz = f64::from(size) * 0.38;
                let ty = f64::from(size) * 0.5 + fsz * 0.35;
                let svg = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}"><rect width="{size}" height="{size}" fill="{bg_hex}"/><text x="{cx:.1}" y="{ty:.1}" text-anchor="middle" font-family="Noto Sans" font-weight="bold" font-size="{fsz:.1}" fill="{fg_hex}">{initials}</text></svg>"##,
                    cx = f64::from(size) * 0.5
                );
                render_svg_str(&svg, Some(size), Some(size), None)?
            };

            let c = f64::from(size) * 0.5;
            let inner_r = (c - ring_w).max(4.0);
            avatar_src =
                apply_circle_sdf(&avatar_src, c, c, inner_r, 0.0, Rgba([0, 0, 0, 0]), None);
            if ring_w > 0.5 {
                let ring_r = c - ring_w * 0.5;
                let ring_svg = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}"><defs><linearGradient id="rg" x1="0%" y1="0%" x2="100%" y2="100%"><stop offset="0%" stop-color="{ring_c1}"/><stop offset="100%" stop-color="{ring_c2}"/></linearGradient></defs><circle cx="{c:.1}" cy="{c:.1}" r="{ring_r:.1}" fill="none" stroke="url(#rg)" stroke-width="{ring_w:.1}"/></svg>"##
                );
                let ring_img = render_svg_str(&ring_svg, Some(size), Some(size), None)?;
                overlay_alpha(&mut avatar_src, &ring_img, 0, 0);
            }
            let out_fmt = if custom_bg.is_some() && valid_output_format(&format) {
                format.as_str()
            } else {
                "png"
            };
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(avatar_src),
                "avatar",
                out_fmt,
                quality,
                custom_bg,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"preset": "profile", "width": size, "height": size, "shape": "circle"}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "social-image-resizer" => {
            let img = load(input, opts)?;
            let fit_mode = str_field(input, &["fit", "mode"]).unwrap_or("cover");
            let pad_col = custom_bg.unwrap_or(Rgba([15, 23, 42, 255]));
            let render_one = |tw: u32, th: u32| -> DynamicImage {
                match fit_mode {
                    "blur" => {
                        let bg_blur = fit_cover(&img, tw, th);
                        let mut blurred =
                            imageproc::filter::gaussian_blur_f32(&bg_blur.to_rgba8(), 18.0);
                        for p in blurred.pixels_mut() {
                            p[0] = (f32::from(p[0]) * 0.65) as u8;
                            p[1] = (f32::from(p[1]) * 0.65) as u8;
                            p[2] = (f32::from(p[2]) * 0.65) as u8;
                        }
                        let fg = fit_inside(&img, tw, th, FilterType::Lanczos3, false);
                        let ox = (tw.saturating_sub(fg.width()) / 2) as i32;
                        let oy = (th.saturating_sub(fg.height()) / 2) as i32;
                        overlay_alpha(&mut blurred, &fg.to_rgba8(), ox, oy);
                        DynamicImage::ImageRgba8(blurred)
                    }
                    "contain" | "letterbox" => {
                        fit_contain_pad(&img, tw, th, FilterType::Lanczos3, pad_col, false)
                    }
                    _ => fit_cover(&img, tw, th),
                }
            };

            if let Some(platforms) = input
                .get("platforms")
                .or_else(|| input.get("presets"))
                .and_then(Value::as_array)
                .filter(|a| !a.is_empty())
            {
                let mut artifacts = Vec::new();
                for p in platforms {
                    if let Some(pname) = p.as_str() {
                        let (tw, th, _) = social_preset(pname);
                        let out = render_one(tw, th);
                        artifacts.push(art_with_options(
                            &out,
                            &sanitize_filename(pname),
                            &format,
                            quality,
                            custom_bg,
                            lossless,
                            false,
                        )?);
                    }
                }
                let count = artifacts.len();
                if count > 1 {
                    let entries: Vec<(String, Vec<u8>)> = artifacts
                        .iter()
                        .map(|a| (a.filename.clone(), a.bytes.clone()))
                        .collect();
                    artifacts.push(make_zip_artifact("social-sizes.zip", &entries)?);
                }
                return Ok(ToolOutput {
                    result: json!({"count": count, "fit": fit_mode}),
                    artifacts,
                    warnings: vec![],
                });
            }

            let w = u64_or(input, "width", 1080).clamp(1, MAX_IMG_DIM) as u32;
            let h = u64_or(input, "height", 1080).clamp(1, MAX_IMG_DIM) as u32;
            let out = render_one(w, h);
            let artifact =
                art_with_options(&out, "social", &format, quality, custom_bg, lossless, false)?;
            Ok(ToolOutput {
                result: json!({"preset": "resizer", "width": w, "height": h, "fit": fit_mode}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "og-image-generator"
        | "instagram-post-image"
        | "instagram-story-image"
        | "x-post-image"
        | "x-banner-image"
        | "linkedin-post-image"
        | "linkedin-banner-image"
        | "youtube-thumbnail"
        | "youtube-channel-banner"
        | "social-image-designer" => {
            let default_preset = match slug {
                "og-image-generator" => "og",
                "instagram-story-image" => "ig-story",
                "x-post-image" => "x-post",
                "x-banner-image" => "x-header",
                "linkedin-post-image" => "li-post",
                "linkedin-banner-image" => "li-banner",
                "youtube-thumbnail" => "yt-thumb",
                "youtube-channel-banner" => "yt-banner",
                _ => {
                    if slug == "instagram-post-image"
                        && str_field(input, &["aspect"]) == Some("4:5")
                    {
                        "ig-portrait"
                    } else {
                        "ig-post"
                    }
                }
            };
            let preset = str_field(input, &["preset", "mode"]).unwrap_or(default_preset);
            let (w, h, label) = social_preset(preset);

            let bg1 = pick_svg_color(input, &["from", "background", "bg"], "#0f172a");
            let bg2_fb = match slug {
                "youtube-thumbnail" => "#7c2d12",
                "og-image-generator" => "#1e1b4b",
                _ => "#1e293b",
            };
            let bg2 = pick_svg_color(input, &["to", "color2"], bg2_fb);
            let accent = sanitize_svg_color(
                str_field(input, &["accent", "badge_color"]).unwrap_or("#14b8a6"),
            );
            let fg_hex = sanitize_svg_color(str_field(input, &["color"]).unwrap_or("#ffffff"));

            let bg_svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs><linearGradient id="sg" x1="0%" y1="0%" x2="100%" y2="100%"><stop offset="0%" stop-color="{bg1}"/><stop offset="100%" stop-color="{bg2}"/></linearGradient></defs><rect width="{w}" height="{h}" fill="url(#sg)"/><circle cx="{c1x:.1}" cy="{c1y:.1}" r="{r1:.1}" fill="{accent}" fill-opacity="0.14"/><circle cx="{c2x:.1}" cy="{c2y:.1}" r="{r2:.1}" fill="#ffffff" fill-opacity="0.06"/></svg>"##,
                c1x = f64::from(w) * 0.85,
                c1y = f64::from(h) * 0.15,
                r1 = f64::from(w.min(h)) * 0.45,
                c2x = f64::from(w) * 0.12,
                c2y = f64::from(h) * 0.9,
                r2 = f64::from(w.min(h)) * 0.35
            );
            let mut canvas = render_svg_str(&bg_svg, Some(w), Some(h), None)?;

            if has_file_input(input) {
                let img = load(input, opts)?;
                let fitted = fit_cover(&img, w, h).to_rgba8();
                overlay_alpha(&mut canvas, &fitted, 0, 0);
                // Dark bottom-to-top scrim for legibility
                let scrim = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs><linearGradient id="sc" x1="0%" y1="0%" x2="0%" y2="100%"><stop offset="0%" stop-color="rgba(15,23,42,0.18)"/><stop offset="100%" stop-color="rgba(15,23,42,0.78)"/></linearGradient></defs><rect width="{w}" height="{h}" fill="url(#sc)"/></svg>"##
                );
                let scrim_img = render_svg_str(&scrim, Some(w), Some(h), None)?;
                overlay_alpha(&mut canvas, &scrim_img, 0, 0);
            }

            if let Ok(logo_b) = bytes_field(input, "logo", Some("logo_path"), opts)
                .or_else(|_| bytes_field(input, "logo_base64", None, opts))
            {
                if let Ok(logo) = load_from_bytes(&logo_b) {
                    let lw = (w / 10).clamp(32, 180);
                    let scaled = fit_inside(&logo, lw, lw, FilterType::Lanczos3, false);
                    let margin = (w / 24).max(20) as i32;
                    overlay_alpha(&mut canvas, &scaled.to_rgba8(), margin, margin);
                }
            }

            // Platform-aware safe zone layout box (x, y, box_w, box_h, align)
            let (sx, sy, sw_box, sh_box, align) = match slug {
                "x-banner-image" => (
                    420u32,
                    80u32,
                    w.saturating_sub(480),
                    h.saturating_sub(160),
                    "start",
                ),
                "linkedin-banner-image" => (
                    440u32,
                    64u32,
                    w.saturating_sub(500),
                    h.saturating_sub(128),
                    "start",
                ),
                "youtube-channel-banner" => {
                    // Mobile center safe area 1546x423
                    let bw = 1480u32.min(w);
                    let bh = 380u32.min(h);
                    ((w - bw) / 2, (h - bh) / 2, bw, bh, "middle")
                }
                "instagram-story-image" => (
                    72u32,
                    320u32,
                    w.saturating_sub(144),
                    h.saturating_sub(680),
                    "start",
                ),
                _ => {
                    let mx = (w / 14).clamp(24, 96);
                    let my = (h / 10).clamp(24, 96);
                    (
                        mx,
                        my,
                        w.saturating_sub(mx * 2),
                        h.saturating_sub(my * 2),
                        "start",
                    )
                }
            };

            let mut overlay_svg = String::new();
            if bool_or(input, "safe_zones", false) {
                overlay_svg.push_str(&format!(
                    r##"<rect x="{sx}" y="{sy}" width="{sw_box}" height="{sh_box}" fill="none" stroke="rgba(255,255,255,0.45)" stroke-width="2" stroke-dasharray="10,8"/>"##
                ));
            }

            let mut cur_y = f64::from(sy) + f64::from(sh_box) * 0.22;
            let text_anchor_x = if align == "middle" {
                f64::from(sx) + f64::from(sw_box) * 0.5
            } else {
                f64::from(sx)
            };

            if let Some(badge) = str_field(input, &["badge", "tag"]) {
                let esc = html_escape(badge);
                let bw = (badge.chars().count().max(3) as f64 * 13.0 + 36.0).min(f64::from(sw_box));
                let bx = if align == "middle" {
                    text_anchor_x - bw * 0.5
                } else {
                    text_anchor_x
                };
                overlay_svg.push_str(&format!(
                    r##"<rect x="{bx:.1}" y="{cur_y:.1}" width="{bw:.1}" height="38" rx="19" fill="{accent}"/><text x="{tx:.1}" y="{ty:.1}" text-anchor="middle" font-family="Noto Sans" font-weight="bold" font-size="18" fill="#ffffff">{esc}</text>"##,
                    tx = bx + bw * 0.5,
                    ty = cur_y + 25.0
                ));
                cur_y += 58.0;
            }

            if let Some(title) = str_field(input, &["text", "title"]) {
                let fsz = (f64::from(h.min(w))
                    * if slug == "youtube-thumbnail" {
                        0.11
                    } else {
                        0.08
                    })
                .clamp(22.0, 128.0) as f32;
                let lines = if let Some(font) = NOTO_FONT.as_ref() {
                    wrap_text_measured(font, fsz, title, sw_box as f32)
                } else {
                    vec![title.to_owned()]
                };
                let lh = f64::from(fsz) * 1.22;
                for line in lines.iter().take(4) {
                    let esc = html_escape(line);
                    let ly = cur_y + f64::from(fsz) * 0.85;
                    if slug == "youtube-thumbnail" {
                        overlay_svg.push_str(&format!(
                            r##"<text x="{text_anchor_x:.1}" y="{ly:.1}" text-anchor="{align}" font-family="Noto Sans" font-weight="bold" font-size="{fsz:.1}" fill="none" stroke="#000000" stroke-width="10" stroke-linejoin="round">{esc}</text>"##
                        ));
                    }
                    overlay_svg.push_str(&format!(
                        r##"<text x="{text_anchor_x:.1}" y="{ly:.1}" text-anchor="{align}" font-family="Noto Sans" font-weight="bold" font-size="{fsz:.1}" fill="{fg_hex}">{esc}</text>"##
                    ));
                    cur_y += lh;
                }
                cur_y += 14.0;
            }

            if let Some(sub) = str_field(input, &["subtitle", "description"]) {
                let fsz = (f64::from(h.min(w)) * 0.042).clamp(16.0, 48.0) as f32;
                let lines = if let Some(font) = NOTO_FONT.as_ref() {
                    wrap_text_measured(font, fsz, sub, sw_box as f32)
                } else {
                    vec![sub.to_owned()]
                };
                for line in lines.iter().take(3) {
                    let esc = html_escape(line);
                    let ly = cur_y + f64::from(fsz) * 0.85;
                    overlay_svg.push_str(&format!(
                        r##"<text x="{text_anchor_x:.1}" y="{ly:.1}" text-anchor="{align}" font-family="Noto Sans" font-size="{fsz:.1}" fill="rgba(226,232,240,0.92)">{esc}</text>"##
                    ));
                    cur_y += f64::from(fsz) * 1.3;
                }
            }

            if let Some(footer) = str_field(input, &["footer", "author", "url"]) {
                let esc = html_escape(footer);
                let fy = f64::from(sy + sh_box) - 16.0;
                overlay_svg.push_str(&format!(
                    r##"<text x="{text_anchor_x:.1}" y="{fy:.1}" text-anchor="{align}" font-family="Noto Sans" font-size="22" fill="rgba(203,213,225,0.9)">{esc}</text>"##
                ));
            }

            if !overlay_svg.is_empty() {
                let full_svg = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{overlay_svg}</svg>"##
                );
                let text_layer = render_svg_str(&full_svg, Some(w), Some(h), None)?;
                overlay_alpha(&mut canvas, &text_layer, 0, 0);
            }

            let out_name = if slug == "og-image-generator" {
                "og"
            } else {
                "social"
            };
            let out_fmt = if slug == "og-image-generator" {
                "png"
            } else {
                format.as_str()
            };
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(canvas),
                out_name,
                out_fmt,
                quality,
                custom_bg,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"preset": preset, "width": w, "height": h, "label": label}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        _ => Err(ToolError::new(
            ErrorCode::Internal,
            format!("unexpected generator op `{slug}`"),
        )),
    }
}
