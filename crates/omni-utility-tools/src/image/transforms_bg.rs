//! Geometry transforms, batch ops, flood-fill background removal, signature trim, inspect, compare, palette, webcam, and GIF tools.

use super::filters::{filter, rgb_to_hsl};
use super::helpers::*;
use crate::common::*;
use image::imageops::FilterType;
use image::{AnimationDecoder as _, DynamicImage, GenericImageView, Rgba, RgbaImage};
use omni_utility_core::{
    sanitize_filename, Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput,
};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::Cursor;

fn parse_aspect_ratio(aspect: &str) -> Option<(f64, f64)> {
    let (a, b) = aspect.trim().split_once(':')?;
    let w: f64 = a.trim().parse().ok()?;
    let h: f64 = b.trim().parse().ok()?;
    if w > 0.0 && h > 0.0 {
        Some((w, h))
    } else {
        None
    }
}

fn crop_by_aspect(img: &DynamicImage, aw: f64, ah: f64, anchor: &str) -> DynamicImage {
    let (iw, ih) = img.dimensions();
    let target_ratio = aw / ah;
    let cur_ratio = f64::from(iw) / f64::from(ih.max(1));
    let (cw, ch) = if cur_ratio > target_ratio {
        ((f64::from(ih) * target_ratio).round().max(1.0) as u32, ih)
    } else {
        (iw, (f64::from(iw) / target_ratio).round().max(1.0) as u32)
    };
    let (x, y) = match anchor.to_ascii_lowercase().as_str() {
        "top" => ((iw.saturating_sub(cw)) / 2, 0),
        "bottom" => ((iw.saturating_sub(cw)) / 2, ih.saturating_sub(ch)),
        "left" => (0, (ih.saturating_sub(ch)) / 2),
        "right" => (iw.saturating_sub(cw), (ih.saturating_sub(ch)) / 2),
        _ => ((iw.saturating_sub(cw)) / 2, (ih.saturating_sub(ch)) / 2),
    };
    img.crop_imm(x, y, cw.min(iw).max(1), ch.min(ih).max(1))
}

#[inline]
fn sample_bilinear_rgba(src: &RgbaImage, sx: f64, sy: f64) -> Option<Rgba<u8>> {
    let (w, h) = src.dimensions();
    if sx < -0.5 || sy < -0.5 || sx > f64::from(w) - 0.5 || sy > f64::from(h) - 0.5 {
        return None;
    }
    let x0 = sx.floor() as i32;
    let y0 = sy.floor() as i32;
    let fx = sx - f64::from(x0);
    let fy = sy - f64::from(y0);
    let get = |ix: i32, iy: i32| -> [f64; 4] {
        if ix < 0 || iy < 0 || ix >= w as i32 || iy >= h as i32 {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            let p = src.get_pixel(ix as u32, iy as u32);
            [
                f64::from(p[0]),
                f64::from(p[1]),
                f64::from(p[2]),
                f64::from(p[3]),
            ]
        }
    };
    let p00 = get(x0, y0);
    let p10 = get(x0 + 1, y0);
    let p01 = get(x0, y0 + 1);
    let p11 = get(x0 + 1, y0 + 1);
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;
    let total_a = p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11;
    if total_a <= 1e-4 {
        return Some(Rgba([0, 0, 0, 0]));
    }
    // Premultiplied interpolation avoids dark fringes along edge transitions.
    let mut rgb = [0.0; 3];
    for c in 0..3 {
        let pm = p00[c] * p00[3] * w00
            + p10[c] * p10[3] * w10
            + p01[c] * p01[3] * w01
            + p11[c] * p11[3] * w11;
        rgb[c] = (pm / total_a).round().clamp(0.0, 255.0);
    }
    Some(Rgba([
        rgb[0] as u8,
        rgb[1] as u8,
        rgb[2] as u8,
        total_a.round().clamp(0.0, 255.0) as u8,
    ]))
}

/// Arbitrary-angle rotation (fast lossless path for 90°/180°/270°, bilinear expanded/cropped for arbitrary angles).
pub fn rotate_arbitrary(
    img: &DynamicImage,
    angle_deg: f64,
    mode: &str,
    bg: Option<Rgba<u8>>,
) -> DynamicImage {
    let norm = angle_deg.rem_euclid(360.0);
    if (norm - 0.0).abs() < 1e-4 || (norm - 360.0).abs() < 1e-4 {
        return img.clone();
    }
    if (norm - 90.0).abs() < 1e-4 {
        return img.rotate90();
    }
    if (norm - 180.0).abs() < 1e-4 {
        return img.rotate180();
    }
    if (norm - 270.0).abs() < 1e-4 {
        return img.rotate270();
    }

    let src = img.to_rgba8();
    let (iw, ih) = src.dimensions();
    let rad = norm.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let (out_w, out_h) = if mode == "crop" || mode == "keep" {
        (iw, ih)
    } else {
        let ew = (f64::from(iw) * cos_a.abs() + f64::from(ih) * sin_a.abs())
            .ceil()
            .clamp(1.0, MAX_IMG_DIM as f64) as u32;
        let eh = (f64::from(iw) * sin_a.abs() + f64::from(ih) * cos_a.abs())
            .ceil()
            .clamp(1.0, MAX_IMG_DIM as f64) as u32;
        (ew, eh)
    };
    let fill = bg.unwrap_or(Rgba([0, 0, 0, 0]));
    let mut out = RgbaImage::from_pixel(out_w, out_h, fill);
    let src_cx = f64::from(iw) * 0.5;
    let src_cy = f64::from(ih) * 0.5;
    let dst_cx = f64::from(out_w) * 0.5;
    let dst_cy = f64::from(out_h) * 0.5;

    for oy in 0..out_h {
        let dy = f64::from(oy) + 0.5 - dst_cy;
        for ox in 0..out_w {
            let dx = f64::from(ox) + 0.5 - dst_cx;
            // Inverse rotate clockwise screen angle
            let sx = dx * cos_a + dy * sin_a + src_cx - 0.5;
            let sy = -dx * sin_a + dy * cos_a + src_cy - 0.5;
            if let Some(sp) = sample_bilinear_rgba(&src, sx, sy) {
                let mut dst_px = fill;
                blend_pixel_over(&mut dst_px, sp);
                out.put_pixel(ox, oy, dst_px);
            }
        }
    }
    let res = DynamicImage::ImageRgba8(out);
    if mode == "crop" {
        // Inscribed rectangle without empty corners when rotated by arbitrary angle
        let (wf, hf) = (f64::from(iw), f64::from(ih));
        let abs_c = cos_a.abs();
        let abs_s = sin_a.abs();
        let (cw, ch) = if wf <= hf {
            let w_ok = if (abs_c - abs_s).abs() > 1e-6 {
                ((wf * abs_c - hf * abs_s) / (abs_c * abs_c - abs_s * abs_s)).abs()
            } else {
                wf * 0.5
            };
            let h_ok = if (abs_c - abs_s).abs() > 1e-6 {
                ((hf * abs_c - wf * abs_s) / (abs_c * abs_c - abs_s * abs_s)).abs()
            } else {
                hf * 0.5
            };
            (w_ok.clamp(1.0, wf) as u32, h_ok.clamp(1.0, hf) as u32)
        } else {
            let side = (wf.min(hf) / (abs_c + abs_s)).max(1.0);
            (
                (side * (wf / wf.min(hf)).min(1.5)).min(wf) as u32,
                side as u32,
            )
        };
        let rx = (out_w.saturating_sub(cw)) / 2;
        let ry = (out_h.saturating_sub(ch)) / 2;
        return res.crop_imm(rx, ry, cw.min(out_w).max(1), ch.min(out_h).max(1));
    }
    res
}

/// Anti-aliased SDF rounded-corner mask with optional background fill.
pub fn apply_rounded_sdf(src: &RgbaImage, radius: f64, bg: Option<Rgba<u8>>) -> RgbaImage {
    let (w, h) = src.dimensions();
    let max_r = f64::from(w.min(h)) * 0.5;
    let r = radius.clamp(0.0, max_r);
    let hw = f64::from(w) * 0.5;
    let hh = f64::from(h) * 0.5;
    let fill = bg.unwrap_or(Rgba([0, 0, 0, 0]));
    let mut out = RgbaImage::from_pixel(w, h, fill);
    for (x, y, p) in out.enumerate_pixels_mut() {
        let px = (f64::from(x) + 0.5 - hw).abs();
        let py = (f64::from(y) + 0.5 - hh).abs();
        let qx = px - (hw - r);
        let qy = py - (hh - r);
        let sd = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
        let cov = (0.5 - sd).clamp(0.0, 1.0);
        if cov > 0.0 {
            let mut sp = *src.get_pixel(x, y);
            sp[3] = (f64::from(sp[3]) * cov).round().clamp(0.0, 255.0) as u8;
            blend_pixel_over(p, sp);
        }
    }
    out
}

/// Anti-aliased SDF circle crop mask with optional ring border and background fill.
pub fn apply_circle_sdf(
    src: &RgbaImage,
    cx: f64,
    cy: f64,
    r: f64,
    border_w: f64,
    border_col: Rgba<u8>,
    bg: Option<Rgba<u8>>,
) -> RgbaImage {
    let (w, h) = src.dimensions();
    let fill = bg.unwrap_or(Rgba([0, 0, 0, 0]));
    let mut out = RgbaImage::from_pixel(w, h, fill);
    let inner_r = (r - border_w).max(0.0);
    for (x, y, p) in out.enumerate_pixels_mut() {
        let d = ((f64::from(x) + 0.5 - cx).powi(2) + (f64::from(y) + 0.5 - cy).powi(2)).sqrt();
        let outer_cov = (0.5 - (d - r)).clamp(0.0, 1.0);
        if outer_cov <= 0.0 {
            continue;
        }
        let mut sp = *src.get_pixel(x, y);
        if border_w > 0.0 && d >= inner_r - 0.5 {
            let ring_mix = (d - (inner_r - 0.5)).clamp(0.0, 1.0);
            sp[0] = blend_scalar(sp[0], border_col[0], ring_mix);
            sp[1] = blend_scalar(sp[1], border_col[1], ring_mix);
            sp[2] = blend_scalar(sp[2], border_col[2], ring_mix);
            sp[3] = blend_scalar(sp[3], border_col[3], ring_mix);
        }
        sp[3] = (f64::from(sp[3]) * outer_cov).round().clamp(0.0, 255.0) as u8;
        blend_pixel_over(p, sp);
    }
    out
}

fn color_dist_rgb(a: Rgba<u8>, b: [u8; 3]) -> f64 {
    let dr = f64::from(a[0]) - f64::from(b[0]);
    let dg = f64::from(a[1]) - f64::from(b[1]);
    let db = f64::from(a[2]) - f64::from(b[2]);
    (dr * dr + dg * dg + db * db).sqrt()
}

/// Sample dominant background color around the 4 outer edges of `img`.
fn sample_border_bg(img: &RgbaImage) -> [u8; 3] {
    let (w, h) = img.dimensions();
    let mut samples = Vec::new();
    for x in 0..w {
        samples.push(img.get_pixel(x, 0));
        if h > 1 {
            samples.push(img.get_pixel(x, h - 1));
        }
    }
    for y in 1..h.saturating_sub(1) {
        samples.push(img.get_pixel(0, y));
        if w > 1 {
            samples.push(img.get_pixel(w - 1, y));
        }
    }
    if samples.is_empty() {
        return [255, 255, 255];
    }
    // Quantize to 16-unit buckets to pick the modal edge color (robust against subjects touching an edge).
    type ColorBinMap = std::collections::HashMap<(u8, u8, u8), (u64, u64, u64, u64)>;
    let mut bins: ColorBinMap = std::collections::HashMap::new();
    for p in samples {
        if p[3] < 32 {
            continue;
        }
        let key = (p[0] / 16, p[1] / 16, p[2] / 16);
        let e = bins.entry(key).or_insert((0, 0, 0, 0));
        e.0 += u64::from(p[0]);
        e.1 += u64::from(p[1]);
        e.2 += u64::from(p[2]);
        e.3 += 1;
    }
    if let Some((_, (sr, sg, sb, cnt))) = bins.into_iter().max_by_key(|(_, v)| v.3) {
        [
            (sr / cnt.max(1)) as u8,
            (sg / cnt.max(1)) as u8,
            (sb / cnt.max(1)) as u8,
        ]
    } else {
        [255, 255, 255]
    }
}

/// BFS flood-fill from image borders + optional user seed points with soft boundary feathering.
fn flood_fill_bg(
    src: &RgbaImage,
    target_rgb: [u8; 3],
    tol: f64,
    feather: f64,
    seeds: &[(u32, u32)],
) -> RgbaImage {
    let (w, h) = src.dimensions();
    let max_dist = tol * 1.732;
    let feather_dist = max_dist + feather.max(0.0) * 1.732;
    let mut visited = vec![false; (w * h) as usize];
    let mut is_bg = vec![false; (w * h) as usize];
    let mut queue = VecDeque::new();

    let mut try_push = |x: u32, y: u32| {
        let idx = (y * w + x) as usize;
        if !visited[idx] {
            let p = *src.get_pixel(x, y);
            if p[3] == 0 || color_dist_rgb(p, target_rgb) <= max_dist {
                visited[idx] = true;
                is_bg[idx] = true;
                queue.push_back((x, y));
            }
        }
    };

    for x in 0..w {
        try_push(x, 0);
        if h > 1 {
            try_push(x, h - 1);
        }
    }
    for y in 0..h {
        try_push(0, y);
        if w > 1 {
            try_push(w - 1, y);
        }
    }
    for &(sx, sy) in seeds {
        if sx < w && sy < h {
            try_push(sx, sy);
        }
    }

    while let Some((cx, cy)) = queue.pop_front() {
        for (nx, ny) in [
            (cx.wrapping_sub(1), cy),
            (cx + 1, cy),
            (cx, cy.wrapping_sub(1)),
            (cx, cy + 1),
        ] {
            if nx < w && ny < h {
                let idx = (ny * w + nx) as usize;
                if !visited[idx] {
                    let p = *src.get_pixel(nx, ny);
                    if p[3] == 0 || color_dist_rgb(p, target_rgb) <= max_dist {
                        visited[idx] = true;
                        is_bg[idx] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
    }

    let mut out = src.clone();
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let p = out.get_pixel_mut(x, y);
            if is_bg[idx] {
                p[3] = 0;
            } else if feather > 0.0 {
                let near_bg = [
                    (x.wrapping_sub(1), y),
                    (x + 1, y),
                    (x, y.wrapping_sub(1)),
                    (x, y + 1),
                ]
                .into_iter()
                .any(|(nx, ny)| nx < w && ny < h && is_bg[(ny * w + nx) as usize]);
                if near_bg {
                    let d = color_dist_rgb(*p, target_rgb);
                    if d <= feather_dist {
                        let t =
                            ((d - max_dist) / (feather_dist - max_dist).max(1.0)).clamp(0.0, 1.0);
                        p[3] = (f64::from(p[3]) * t).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }
    out
}

fn otsu_threshold(luma: &[u8]) -> u8 {
    let mut hist = [0u64; 256];
    for &v in luma {
        hist[usize::from(v)] += 1;
    }
    let total = luma.len() as f64;
    if total <= 0.0 {
        return 160;
    }
    let mut sum_all = 0.0_f64;
    for (i, &cnt) in hist.iter().enumerate() {
        sum_all += (i as f64) * (cnt as f64);
    }
    let mut sum_b = 0.0_f64;
    let mut w_b = 0.0_f64;
    let mut max_var = -1.0_f64;
    let mut best = 160u8;
    for (t, &cnt) in hist.iter().enumerate() {
        w_b += cnt as f64;
        if w_b == 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0.0 {
            break;
        }
        sum_b += (t as f64) * (cnt as f64);
        let m_b = sum_b / w_b;
        let m_f = (sum_all - sum_b) / w_f;
        let between = w_b * w_f * (m_b - m_f) * (m_b - m_f);
        if between > max_var {
            max_var = between;
            best = t as u8;
        }
    }
    best.clamp(110, 215)
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let format = input_format(input, "png");
    let quality = input_quality(input, 82);
    let lossless = input_lossless(input);
    let bg = str_field(input, &["background", "bg"]).and_then(|s| parse_color(s, 255));

    match slug {
        "crop-image"
        | "circle-crop-image"
        | "rotate-image"
        | "flip-image"
        | "round-image-corners"
        | "add-image-border" => {
            let img = load(input, opts)?;
            let out = match slug {
                "crop-image" => {
                    if let Some((aw, ah)) =
                        str_field(input, &["aspect"]).and_then(parse_aspect_ratio)
                    {
                        let anchor = str_field(input, &["anchor"]).unwrap_or("center");
                        crop_by_aspect(&img, aw, ah, anchor)
                    } else {
                        let x = (u64_or(input, "x", 0) as u32).min(img.width().saturating_sub(1));
                        let y = (u64_or(input, "y", 0) as u32).min(img.height().saturating_sub(1));
                        let w = (u64_or(input, "width", u64::from(img.width())) as u32)
                            .clamp(1, img.width().saturating_sub(x).max(1));
                        let h = (u64_or(input, "height", u64::from(img.height())) as u32)
                            .clamp(1, img.height().saturating_sub(y).max(1));
                        img.crop_imm(x, y, w, h)
                    }
                }
                "circle-crop-image" => {
                    let size = u64_or(input, "size", u64::from(img.width().min(img.height())))
                        .clamp(1, MAX_IMG_DIM) as u32;
                    let src = fit_cover(&img, size, size).to_rgba8();
                    let cx = input
                        .get("cx")
                        .and_then(Value::as_f64)
                        .unwrap_or(f64::from(size) * 0.5);
                    let cy = input
                        .get("cy")
                        .and_then(Value::as_f64)
                        .unwrap_or(f64::from(size) * 0.5);
                    let border_w =
                        f64_or(input, "border_width", 0.0).clamp(0.0, f64::from(size) * 0.25);
                    let border_col = hex_rgba(
                        str_field(input, &["border_color"]).unwrap_or("#ffffff"),
                        255,
                    );
                    DynamicImage::ImageRgba8(apply_circle_sdf(
                        &src,
                        cx,
                        cy,
                        f64::from(size) * 0.5,
                        border_w,
                        border_col,
                        bg,
                    ))
                }
                "rotate-image" => {
                    let deg = input
                        .get("angle_deg")
                        .or_else(|| input.get("degrees"))
                        .or_else(|| input.get("angle"))
                        .and_then(Value::as_f64)
                        .unwrap_or(90.0);
                    let mode = str_field(input, &["mode"]).unwrap_or("expand");
                    let mut rot = rotate_arbitrary(&img, deg, mode, bg);
                    if bool_or(input, "flip_h", false) {
                        rot = rot.fliph();
                    }
                    if bool_or(input, "flip_v", false) {
                        rot = rot.flipv();
                    }
                    rot
                }
                "flip-image" => {
                    let v = bool_or(input, "vertical", false);
                    let h = bool_or(input, "horizontal", !v);
                    let both = str_field(input, &["mode", "direction"]) == Some("both") || (h && v);
                    if both {
                        img.fliph().flipv()
                    } else if v {
                        img.flipv()
                    } else {
                        img.fliph()
                    }
                }
                "round-image-corners" => {
                    let src = img.to_rgba8();
                    let (w, h) = src.dimensions();
                    let r = f64_or(input, "radius", 32.0).clamp(0.0, f64::from(w.min(h)) * 0.5);
                    DynamicImage::ImageRgba8(apply_rounded_sdf(&src, r, bg))
                }
                _ => {
                    let style = str_field(input, &["style"]).unwrap_or("solid");
                    let border = u64_or(input, "border", 24).min(512) as u32;
                    let color = hex_rgba(str_field(input, &["color"]).unwrap_or("#ffffff"), 255);
                    let radius = f64_or(input, "radius", 0.0).clamp(0.0, 256.0);
                    let bottom_extra = if style == "polaroid" {
                        (border * 3).max(48)
                    } else {
                        u64_or(input, "bottom", u64::from(border)).min(512) as u32
                    };
                    let top = u64_or(input, "top", u64::from(border)).min(512) as u32;
                    let left = u64_or(input, "left", u64::from(border)).min(512) as u32;
                    let right = u64_or(input, "right", u64::from(border)).min(512) as u32;
                    let mut framed = RgbaImage::from_pixel(
                        img.width() + left + right,
                        img.height() + top + bottom_extra,
                        color,
                    );
                    overlay_alpha(&mut framed, &img.to_rgba8(), left as i32, top as i32);
                    if style == "polaroid" {
                        if let Some(cap) = str_field(input, &["caption", "text"]) {
                            draw_wrapped_alpha(
                                &mut framed,
                                cap,
                                WrappedTextBox {
                                    x: left as i32,
                                    y: (top + img.height() + 12) as i32,
                                    size: (f32::from(bottom_extra as u16) * 0.42).clamp(14.0, 48.0),
                                    color: Rgba([31, 41, 55, 255]),
                                    max_width: img.width().max(32),
                                    align: "center",
                                },
                            );
                        }
                    }
                    let final_rgba = if radius > 0.0 {
                        apply_rounded_sdf(&framed, radius, None)
                    } else {
                        framed
                    };
                    DynamicImage::ImageRgba8(final_rgba)
                }
            };
            let artifact =
                art_with_options(&out, "transformed", &format, quality, bg, lossless, false)?;
            Ok(ToolOutput {
                result: json!({"width": out.width(), "height": out.height()}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "batch-crop-images"
        | "batch-resize-images"
        | "batch-rotate-images"
        | "transform-image"
        | "batch-image-processor" => {
            let files: Vec<Value> = if let Some(arr) = input.get("files").and_then(Value::as_array)
            {
                arr.clone()
            } else if slug == "transform-image" && has_file_input(input) {
                vec![input.clone()]
            } else {
                Vec::new()
            };
            if files.is_empty() {
                return Err(ToolError::field("files", "image list is required"));
            }
            let mut artifacts = Vec::new();
            let mut warnings = Vec::new();
            let (w, h) = dims(input, (0, 0));
            let deg = input
                .get("angle_deg")
                .or_else(|| input.get("degrees"))
                .or_else(|| input.get("angle"))
                .and_then(Value::as_f64)
                .unwrap_or(if slug == "batch-rotate-images" {
                    90.0
                } else {
                    0.0
                });
            let filter_type = filter_type_from_str(
                str_field(input, &["filter", "resample"]).unwrap_or("lanczos3"),
            );
            let rename_tpl = if slug == "batch-image-processor" {
                str_field(input, &["template"])
                    .or_else(|| str_field(input, &["pattern"]).filter(|s| s.contains('{')))
            } else {
                str_field(input, &["template"])
            };

            for (i, f) in files.iter().enumerate() {
                let img = match load(f, opts) {
                    Ok(im) => im,
                    Err(e) if matches!(e.code, ErrorCode::NetworkDenied | ErrorCode::TooLarge) => {
                        return Err(e);
                    }
                    Err(_) => {
                        warnings.push(format!("image {i} could not be read"));
                        continue;
                    }
                };
                let raw_name = f.get("name").and_then(Value::as_str).unwrap_or("image");
                let stem_orig = raw_name.rsplit_once('.').map_or(raw_name, |(s, _)| s);
                let out_stem = if let Some(tpl) = rename_tpl {
                    let s = tpl
                        .replace("{ten}", stem_orig)
                        .replace("{name}", stem_orig)
                        .replace("{stt}", &(i + 1).to_string())
                        .replace("{index}", &(i + 1).to_string());
                    sanitize_filename(s.trim_end_matches(&format!(".{format}")))
                } else {
                    sanitize_filename(stem_orig)
                };

                let out = match slug {
                    "batch-crop-images" => {
                        let cropped = if let Some((aw, ah)) =
                            str_field(input, &["aspect"]).and_then(parse_aspect_ratio)
                        {
                            let anchor = str_field(input, &["anchor"]).unwrap_or("center");
                            crop_by_aspect(&img, aw, ah, anchor)
                        } else {
                            let cx =
                                (u64_or(input, "x", 0) as u32).min(img.width().saturating_sub(1));
                            let cy =
                                (u64_or(input, "y", 0) as u32).min(img.height().saturating_sub(1));
                            let cw = if w > 0 {
                                w.clamp(1, img.width().saturating_sub(cx).max(1))
                            } else {
                                img.width().saturating_sub(cx).max(1)
                            };
                            let ch = if h > 0 {
                                h.clamp(1, img.height().saturating_sub(cy).max(1))
                            } else {
                                img.height().saturating_sub(cy).max(1)
                            };
                            img.crop_imm(cx, cy, cw, ch)
                        };
                        if let Some(ow) = input
                            .get("output_width")
                            .and_then(Value::as_u64)
                            .filter(|&v| v > 0)
                        {
                            let tw = ow.clamp(1, MAX_IMG_DIM) as u32;
                            let th = ((f64::from(cropped.height()) * f64::from(tw)
                                / f64::from(cropped.width().max(1)))
                            .round() as u32)
                                .clamp(1, MAX_IMG_DIM as u32);
                            cropped.resize_exact(tw, th, filter_type)
                        } else {
                            cropped
                        }
                    }
                    "batch-rotate-images" => {
                        let mode = str_field(input, &["mode"]).unwrap_or("expand");
                        let mut rot = rotate_arbitrary(&img, deg, mode, bg);
                        if bool_or(input, "flip_h", false) {
                            rot = rot.fliph();
                        }
                        if bool_or(input, "flip_v", false) || bool_or(input, "vertical", false) {
                            rot = rot.flipv();
                        }
                        rot
                    }
                    "transform-image" => {
                        let mode = str_field(input, &["mode"]).unwrap_or("expand");
                        let mut cur = rotate_arbitrary(&img, deg, mode, bg);
                        if bool_or(input, "flip_h", false) {
                            cur = cur.fliph();
                        }
                        if bool_or(input, "flip_v", false) || bool_or(input, "vertical", false) {
                            cur = cur.flipv();
                        }
                        if let Some((aw, ah)) =
                            str_field(input, &["aspect"]).and_then(parse_aspect_ratio)
                        {
                            let anchor = str_field(input, &["anchor"]).unwrap_or("center");
                            cur = crop_by_aspect(&cur, aw, ah, anchor);
                        } else if input.get("x").is_some()
                            || input.get("y").is_some()
                            || (w > 0 && h > 0 && bool_or(input, "crop", false))
                        {
                            let cx =
                                (u64_or(input, "x", 0) as u32).min(cur.width().saturating_sub(1));
                            let cy =
                                (u64_or(input, "y", 0) as u32).min(cur.height().saturating_sub(1));
                            let cw = if w > 0 {
                                w.clamp(1, cur.width().saturating_sub(cx).max(1))
                            } else {
                                cur.width().saturating_sub(cx).max(1)
                            };
                            let ch = if h > 0 {
                                h.clamp(1, cur.height().saturating_sub(cy).max(1))
                            } else {
                                cur.height().saturating_sub(cy).max(1)
                            };
                            cur = cur.crop_imm(cx, cy, cw, ch);
                        } else if w > 0 || h > 0 {
                            let tw = if w > 0 { w } else { cur.width() };
                            let th = if h > 0 { h } else { cur.height() };
                            cur = fit_inside(&cur, tw, th, filter_type, false);
                        }
                        cur
                    }
                    _ => {
                        // batch-resize-images & batch-image-processor
                        let percent = input
                            .get("percent")
                            .and_then(Value::as_f64)
                            .filter(|&p| p > 0.0);
                        let no_upscale = bool_or(input, "no_upscale", false);
                        if let Some(pct) = percent {
                            let factor = (pct / 100.0).clamp(0.01, 20.0);
                            let factor = if no_upscale { factor.min(1.0) } else { factor };
                            let nw = ((f64::from(img.width()) * factor).round() as u32)
                                .clamp(1, MAX_IMG_DIM as u32);
                            let nh = ((f64::from(img.height()) * factor).round() as u32)
                                .clamp(1, MAX_IMG_DIM as u32);
                            img.resize_exact(nw, nh, filter_type)
                        } else if w > 0 && h > 0 {
                            match str_field(input, &["fit"]).unwrap_or("fill") {
                                "cover" => fit_cover_filter(&img, w, h, filter_type),
                                "contain" | "inside" => {
                                    fit_inside(&img, w, h, filter_type, no_upscale)
                                }
                                _ => img.resize_exact(w, h, filter_type),
                            }
                        } else if w > 0 {
                            let tw = if no_upscale { w.min(img.width()) } else { w };
                            let th = ((f64::from(img.height()) * f64::from(tw)
                                / f64::from(img.width().max(1)))
                            .round() as u32)
                                .clamp(1, MAX_IMG_DIM as u32);
                            img.resize_exact(tw, th, filter_type)
                        } else if h > 0 {
                            let th = if no_upscale { h.min(img.height()) } else { h };
                            let tw = ((f64::from(img.width()) * f64::from(th)
                                / f64::from(img.height().max(1)))
                            .round() as u32)
                                .clamp(1, MAX_IMG_DIM as u32);
                            img.resize_exact(tw, th, filter_type)
                        } else {
                            img
                        }
                    }
                };
                artifacts.push(art_with_options(
                    &out, &out_stem, &format, quality, bg, lossless, false,
                )?);
            }

            let count = artifacts.len();
            if count > 1 || bool_or(input, "zip", false) {
                let entries: Vec<(String, Vec<u8>)> = artifacts
                    .iter()
                    .map(|a| (a.filename.clone(), a.bytes.clone()))
                    .collect();
                artifacts.push(make_zip_artifact("batch.zip", &entries)?);
            }
            Ok(ToolOutput {
                result: json!({"count": count, "warnings": warnings.len()}),
                artifacts,
                warnings,
            })
        }
        "remove-image-background" | "chroma-key-image" | "remove-white-background" => {
            let img = load(input, opts)?;
            let src = img.to_rgba8();
            let tolerance = f64_or(input, "tolerance", 32.0).clamp(0.0, 255.0);
            let feather = f64_or(input, "feather", 12.0).clamp(0.0, 80.0);
            let seeds: Vec<(u32, u32)> = input
                .get("points")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|p| {
                            Some((
                                p.get("x").and_then(Value::as_u64)? as u32,
                                p.get("y").and_then(Value::as_u64)? as u32,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();

            let mut out = match slug {
                "chroma-key-image" => {
                    let key_mode = str_field(input, &["key", "color"]).unwrap_or("green");
                    let despill = f64_or(input, "despill", 0.8).clamp(0.0, 1.0);
                    let custom_key = if key_mode != "green" && key_mode != "blue" {
                        parse_color(key_mode, 255)
                    } else {
                        None
                    };
                    let mut res = src.clone();
                    for p in res.pixels_mut() {
                        if let Some(kc) = custom_key {
                            let d = color_dist_rgb(*p, [kc[0], kc[1], kc[2]]);
                            let hard = tolerance * 1.35;
                            let soft = hard + feather * 1.35;
                            if d <= hard {
                                p[3] = 0;
                            } else if d < soft {
                                let t = (d - hard) / (soft - hard).max(1.0);
                                p[3] = (f64::from(p[3]) * t).round().clamp(0.0, 255.0) as u8;
                            }
                        } else if key_mode == "blue" {
                            let b_excess = f64::from(p[2]) - f64::from(p[0].max(p[1]));
                            let thresh = (50.0 - tolerance * 0.5).max(8.0);
                            if f64::from(p[2]) > 80.0 && b_excess > thresh {
                                let t = if feather > 0.0 {
                                    (1.0 - (b_excess - thresh) / feather.max(1.0)).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                p[3] = (f64::from(p[3]) * t).round().clamp(0.0, 255.0) as u8;
                            }
                            if despill > 0.0 && p[3] > 0 {
                                let limit = p[0].max(p[1]);
                                if p[2] > limit {
                                    p[2] = blend_scalar(p[2], limit, despill);
                                }
                            }
                        } else {
                            let g_excess = f64::from(p[1]) - f64::from(p[0].max(p[2]));
                            let thresh = (50.0 - tolerance * 0.5).max(8.0);
                            if f64::from(p[1]) > 80.0 && g_excess > thresh {
                                let t = if feather > 0.0 {
                                    (1.0 - (g_excess - thresh) / feather.max(1.0)).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                p[3] = (f64::from(p[3]) * t).round().clamp(0.0, 255.0) as u8;
                            }
                            if despill > 0.0 && p[3] > 0 {
                                let limit = p[0].max(p[2]);
                                if p[1] > limit {
                                    p[1] = blend_scalar(p[1], limit, despill);
                                }
                            }
                        }
                    }
                    res
                }
                "remove-white-background" => {
                    let edge_only = bool_or(input, "edge_only", true);
                    if edge_only {
                        flood_fill_bg(&src, [255, 255, 255], tolerance, feather, &seeds)
                    } else {
                        let mut res = src.clone();
                        for p in res.pixels_mut() {
                            let dist = f64::from(
                                (255 - i32::from(p[0]))
                                    .max(255 - i32::from(p[1]))
                                    .max(255 - i32::from(p[2])),
                            );
                            if dist <= tolerance {
                                p[3] = 0;
                            } else if feather > 0.0 && dist < tolerance + feather {
                                let t = (dist - tolerance) / feather.max(1.0);
                                p[3] = (f64::from(p[3]) * t).round().clamp(0.0, 255.0) as u8;
                            }
                        }
                        res
                    }
                }
                _ => {
                    let bg_sample = str_field(input, &["bg_color", "key_color"])
                        .and_then(|s| parse_color(s, 255))
                        .map(|c| [c[0], c[1], c[2]])
                        .unwrap_or_else(|| sample_border_bg(&src));
                    flood_fill_bg(&src, bg_sample, tolerance, feather, &seeds)
                }
            };

            if let Some(replace_bg) = str_field(input, &["replace_bg", "background", "bg"])
                .and_then(|s| parse_color(s, 255))
                .filter(|c| c[3] > 0)
            {
                let mut canvas = RgbaImage::from_pixel(out.width(), out.height(), replace_bg);
                overlay_alpha(&mut canvas, &out, 0, 0);
                out = canvas;
            }
            let out_fmt = if bg.is_some() && valid_output_format(&format) {
                format.as_str()
            } else {
                "png"
            };
            let artifact = art_with_options(
                &DynamicImage::ImageRgba8(out),
                "no-bg",
                out_fmt,
                quality,
                bg,
                lossless,
                false,
            )?;
            Ok(ToolOutput {
                result: json!({"tolerance": tolerance, "feather": feather}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "extract-signature" => {
            let img = load(input, opts)?;
            let gray = img.to_luma8();
            let luma_slice = gray.as_raw();
            let auto_th = otsu_threshold(luma_slice);
            let th = input
                .get("threshold")
                .and_then(Value::as_u64)
                .map_or(auto_th, |v| v.clamp(10, 250) as u8);
            let ink = hex_rgba(
                str_field(input, &["color", "ink_color"]).unwrap_or("#111827"),
                255,
            );
            let padding = u64_or(input, "padding", 12).min(128) as u32;
            let (w, h) = gray.dimensions();
            let mut full = RgbaImage::new(w, h);
            let mut min_x = w;
            let mut min_y = h;
            let mut max_x = 0u32;
            let mut max_y = 0u32;
            let soft = f64::from(th) + 18.0;

            for (x, y, p) in gray.enumerate_pixels() {
                let v = f64::from(p[0]);
                if v < soft {
                    let alpha = if v <= f64::from(th) - 18.0 {
                        255
                    } else {
                        (((soft - v) / 36.0).clamp(0.0, 1.0) * 255.0).round() as u8
                    };
                    if alpha > 0 {
                        full.put_pixel(x, y, Rgba([ink[0], ink[1], ink[2], alpha]));
                        min_x = min_x.min(x);
                        min_y = min_y.min(y);
                        max_x = max_x.max(x);
                        max_y = max_y.max(y);
                    }
                }
            }

            let trimmed = if min_x <= max_x && min_y <= max_y {
                let cw = (max_x - min_x + 1).max(1);
                let ch = (max_y - min_y + 1).max(1);
                let cropped = DynamicImage::ImageRgba8(full).crop_imm(min_x, min_y, cw, ch);
                let mut padded =
                    RgbaImage::from_pixel(cw + padding * 2, ch + padding * 2, Rgba([0, 0, 0, 0]));
                overlay_alpha(
                    &mut padded,
                    &cropped.to_rgba8(),
                    padding as i32,
                    padding as i32,
                );
                padded
            } else {
                full
            };
            let (ow, oh) = trimmed.dimensions();
            let artifact = art(
                &DynamicImage::ImageRgba8(trimmed),
                "signature",
                "png",
                quality,
            )?;
            Ok(ToolOutput {
                result: json!({"threshold": th, "width": ow, "height": oh}),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "image-metadata-viewer" => {
            let data = bytes(input, opts)?;
            let img = load_from_bytes(&data)?;
            let exif = crate::file::exif_json_public(&data).unwrap_or(Value::Null);
            let fmt = image::guess_format(&data).ok().map(|f| format!("{f:?}"));
            let g = gcd_u32(img.width(), img.height());
            Ok(ToolOutput::json(json!({
                "width": img.width(),
                "height": img.height(),
                "ratio": format!("{}:{}", img.width() / g, img.height() / g),
                "has_alpha": img.color().has_alpha(),
                "color_type": format!("{:?}", img.color()),
                "format": fmt,
                "exif": exif,
                "bytes": data.len(),
            })))
        }
        "remove-image-metadata" => match crate::file::run("remove-image-exif", input, opts) {
            Ok(out) => Ok(out),
            Err(e) if e.code == ErrorCode::UnsupportedFormat => {
                let data = bytes(input, opts)?;
                let img = load_from_bytes(&data)?;
                let fmt = image::guess_format(&data)
                    .map(|f| match f {
                        image::ImageFormat::Bmp => "bmp",
                        image::ImageFormat::Gif => "gif",
                        image::ImageFormat::Tiff => "tiff",
                        image::ImageFormat::Jpeg => "jpg",
                        image::ImageFormat::WebP => "webp",
                        _ => "png",
                    })
                    .unwrap_or("png");
                let artifact = art(&img, "clean", fmt, 92)?;
                Ok(ToolOutput {
                    result: json!({
                        "before": data.len(),
                        "after": artifact.bytes.len(),
                        "mime": artifact.mime,
                    }),
                    artifacts: vec![artifact],
                    warnings: vec![],
                })
            }
            Err(e) => Err(e),
        },
        "image-dimensions-viewer" | "image-viewer" => {
            let data = bytes(input, opts)?;
            let img = load_from_bytes(&data)?;
            let (w, h) = img.dimensions();
            let g = gcd_u32(w, h);
            let orient = if w > h {
                "landscape"
            } else if h > w {
                "portrait"
            } else {
                "square"
            };
            if slug == "image-dimensions-viewer" {
                return Ok(ToolOutput::json(json!({
                    "width": w,
                    "height": h,
                    "aspect": format!("{:.3}", f64::from(w) / f64::from(h.max(1))),
                    "ratio": format!("{}:{}", w / g, h / g),
                    "orientation": orient,
                    "megapixels": (f64::from(w) * f64::from(h) / 1_000_000.0 * 100.0).round() / 100.0,
                    "bytes": data.len(),
                })));
            }
            // image-viewer: interactive preview transform + color/luminance inspection
            let mut view = img.clone();
            if let Some(deg) = input.get("rotate").and_then(Value::as_f64) {
                view = rotate_arbitrary(&view, deg, "expand", bg);
            }
            if bool_or(input, "flip_h", false) {
                view = view.fliph();
            }
            if bool_or(input, "flip_v", false) {
                view = view.flipv();
            }
            if let Some(f) = str_field(input, &["filter"]) {
                view = filter(&view, f, input);
            }
            let rgba = view.to_rgba8();
            let mut sum_luma = 0.0_f64;
            let mut min_luma = 255.0_f64;
            let mut max_luma = 0.0_f64;
            for p in rgba.pixels() {
                let y = 0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2]);
                sum_luma += y;
                min_luma = min_luma.min(y);
                max_luma = max_luma.max(y);
            }
            let n = rgba.pixels().len().max(1) as f64;
            let preview =
                art_with_options(&view, "preview", &format, quality, bg, lossless, false)?;
            Ok(ToolOutput {
                result: json!({
                    "width": view.width(),
                    "height": view.height(),
                    "aspect": format!("{:.3}", f64::from(view.width()) / f64::from(view.height().max(1))),
                    "ratio": format!("{}:{}", w / g, h / g),
                    "orientation": orient,
                    "megapixels": (f64::from(w) * f64::from(h) / 1_000_000.0 * 100.0).round() / 100.0,
                    "has_alpha": view.color().has_alpha(),
                    "avg_luminance": (sum_luma / n * 100.0).round() / 100.0,
                    "min_luminance": min_luma.round(),
                    "max_luminance": max_luma.round(),
                    "bytes": data.len(),
                }),
                artifacts: vec![preview],
                warnings: vec![],
            })
        }
        "compare-images" => {
            let left_bytes = bytes_field(input, "left", Some("left_path"), opts)?;
            let right_bytes = bytes_field(input, "right", Some("right_path"), opts)?;
            let a = load_from_bytes(&left_bytes)?;
            let b = load_from_bytes(&right_bytes)?;
            let same_dims = a.dimensions() == b.dimensions();
            let threshold = f64_or(input, "threshold", 2.0).clamp(0.0, 255.0);
            let mode = str_field(input, &["mode"]).unwrap_or("diff");
            let w = a.width().min(b.width()).max(1);
            let h = a.height().min(b.height()).max(1);
            let ar = if str_field(input, &["fit"]) == Some("crop") {
                a.crop_imm(0, 0, w, h).to_rgba8()
            } else {
                a.resize_exact(w, h, FilterType::Lanczos3).to_rgba8()
            };
            let br = if str_field(input, &["fit"]) == Some("crop") {
                b.crop_imm(0, 0, w, h).to_rgba8()
            } else {
                b.resize_exact(w, h, FilterType::Lanczos3).to_rgba8()
            };
            let mut diff = RgbaImage::new(w, h);
            let mut changed = 0usize;
            let mut sse = 0.0_f64;
            let mut max_diff = 0.0_f64;
            for y in 0..h {
                for x in 0..w {
                    let pa = ar.get_pixel(x, y);
                    let pb = br.get_pixel(x, y);
                    let dr = f64::from(pa[0]) - f64::from(pb[0]);
                    let dg = f64::from(pa[1]) - f64::from(pb[1]);
                    let db = f64::from(pa[2]) - f64::from(pb[2]);
                    let d = (dr.abs() + dg.abs() + db.abs()) / 3.0;
                    sse += dr * dr + dg * dg + db * db;
                    max_diff = max_diff.max(d);
                    if d > threshold {
                        changed += 1;
                    }
                    if mode == "overlay" {
                        let boost = (d * 2.5).min(255.0) as u8;
                        diff.put_pixel(
                            x,
                            y,
                            Rgba([
                                blend_scalar(pa[0], 255, f64::from(boost) / 255.0),
                                blend_scalar(pa[1], 0, f64::from(boost) / 255.0),
                                blend_scalar(pa[2], 60, f64::from(boost) / 255.0),
                                255,
                            ]),
                        );
                    } else {
                        let v = (d.min(255.0)) as u8;
                        diff.put_pixel(x, y, Rgba([v, 0, 0, 255]));
                    }
                }
            }
            let out_img = if mode == "side-by-side" {
                let gap = 8u32;
                let mut sbs = RgbaImage::from_pixel(w * 2 + gap, h, Rgba([241, 245, 249, 255]));
                overlay_alpha(&mut sbs, &ar, 0, 0);
                overlay_alpha(&mut sbs, &br, (w + gap) as i32, 0);
                DynamicImage::ImageRgba8(sbs)
            } else {
                DynamicImage::ImageRgba8(diff)
            };
            let mse = sse / (3.0 * f64::from((w * h).max(1)));
            let psnr = if mse <= 1e-9 {
                99.99
            } else {
                (10.0 * (255.0_f64 * 255.0 / mse).log10() * 100.0).round() / 100.0
            };
            let artifact = art(&out_img, "diff", "png", quality)?;
            Ok(ToolOutput {
                result: json!({
                    "changed_pixels": changed,
                    "total": w * h,
                    "percent": (changed as f64 / f64::from((w * h).max(1)) * 10000.0).round() / 100.0,
                    "psnr": psnr,
                    "max_diff": (max_diff * 100.0).round() / 100.0,
                    "same_dimensions": same_dims,
                }),
                artifacts: vec![artifact],
                warnings: vec![],
            })
        }
        "extract-image-palette" | "image-color-picker" => {
            let img = load(input, opts)?;
            let count = u64_or(input, "count", 8).clamp(2, 16) as usize;
            let small = img.resize_exact(96, 96, FilterType::Triangle).to_rgb8();
            let pixels: Vec<[f64; 3]> = small
                .pixels()
                .map(|p| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])])
                .collect();
            // Deterministic farthest-first init + 6 k-means iterations
            let mut centers: Vec<[f64; 3]> = Vec::with_capacity(count);
            if let Some(&first) = pixels.first() {
                centers.push(first);
            }
            while centers.len() < count && centers.len() < pixels.len() {
                let mut best_p = pixels[0];
                let mut best_d = -1.0_f64;
                for &p in &pixels {
                    let min_c = centers
                        .iter()
                        .map(|c| {
                            (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2)
                        })
                        .fold(f64::MAX, f64::min);
                    if min_c > best_d {
                        best_d = min_c;
                        best_p = p;
                    }
                }
                centers.push(best_p);
            }
            let mut counts = vec![0usize; centers.len()];
            for _ in 0..6 {
                let mut sums = vec![[0.0; 3]; centers.len()];
                counts.fill(0);
                for &p in &pixels {
                    let mut bi = 0usize;
                    let mut bd = f64::MAX;
                    for (ci, c) in centers.iter().enumerate() {
                        let d =
                            (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2);
                        if d < bd {
                            bd = d;
                            bi = ci;
                        }
                    }
                    sums[bi][0] += p[0];
                    sums[bi][1] += p[1];
                    sums[bi][2] += p[2];
                    counts[bi] += 1;
                }
                for (ci, c) in centers.iter_mut().enumerate() {
                    if counts[ci] > 0 {
                        let n = counts[ci] as f64;
                        c[0] = sums[ci][0] / n;
                        c[1] = sums[ci][1] / n;
                        c[2] = sums[ci][2] / n;
                    }
                }
            }
            let total_px = pixels.len().max(1) as f64;
            let mut zipped: Vec<(usize, [u8; 3])> = centers
                .into_iter()
                .zip(counts)
                .filter(|(_, cnt)| *cnt > 0)
                .map(|(c, cnt)| {
                    (
                        cnt,
                        [
                            c[0].round().clamp(0.0, 255.0) as u8,
                            c[1].round().clamp(0.0, 255.0) as u8,
                            c[2].round().clamp(0.0, 255.0) as u8,
                        ],
                    )
                })
                .collect();
            zipped.sort_by_key(|a| std::cmp::Reverse(a.0));
            let colors: Vec<String> = zipped
                .iter()
                .map(|(_, [r, g, b])| format!("#{r:02x}{g:02x}{b:02x}"))
                .collect();

            if slug == "image-color-picker" {
                let px = u64_or(input, "x", u64::from(img.width() / 2))
                    .min(u64::from(img.width().saturating_sub(1))) as u32;
                let py = u64_or(input, "y", u64::from(img.height() / 2))
                    .min(u64::from(img.height().saturating_sub(1))) as u32;
                let p = img.get_pixel(px, py);
                let hex = format!("#{:02x}{:02x}{:02x}", p[0], p[1], p[2]);
                let (h, s, l) = rgb_to_hsl(p[0], p[1], p[2]);
                return Ok(ToolOutput::json(json!({
                    "hex": hex,
                    "rgb": [p[0], p[1], p[2]],
                    "rgba": [p[0], p[1], p[2], p[3]],
                    "hsl": format!("hsl({}, {}%, {}%)", h.round() as u32, (s * 100.0).round() as u32, (l * 100.0).round() as u32),
                    "x": px,
                    "y": py,
                    "colors": colors,
                    "average": colors.first(),
                })));
            }

            let palette_detail: Vec<Value> = zipped
                .iter()
                .map(|(cnt, [r, g, b])| {
                    let (h, s, l) = rgb_to_hsl(*r, *g, *b);
                    json!({
                        "hex": format!("#{r:02x}{g:02x}{b:02x}"),
                        "rgb": [r, g, b],
                        "hsl": format!("hsl({}, {}%, {}%)", h.round() as u32, (s * 100.0).round() as u32, (l * 100.0).round() as u32),
                        "percent": ((*cnt as f64 / total_px) * 1000.0).round() / 10.0,
                    })
                })
                .collect();
            let css_vars: String = colors
                .iter()
                .enumerate()
                .map(|(i, hex)| format!("  --color-{}: {hex};", i + 1))
                .collect::<Vec<_>>()
                .join("\n");
            let sw = 64u32;
            let sh = 64u32;
            let mut swatch = RgbaImage::new((zipped.len().max(1) as u32) * sw, sh);
            for (idx, (_, [r, g, b])) in zipped.iter().enumerate() {
                for y in 0..sh {
                    for x in (idx as u32 * sw)..((idx as u32 + 1) * sw) {
                        swatch.put_pixel(x, y, Rgba([*r, *g, *b, 255]));
                    }
                }
            }
            let art_swatch = art(&DynamicImage::ImageRgba8(swatch), "palette", "png", quality)?;
            Ok(ToolOutput {
                result: json!({
                    "colors": colors,
                    "average": colors.first(),
                    "palette": palette_detail,
                    "css": format!(":root {{\n{css_vars}\n}}"),
                }),
                artifacts: vec![art_swatch],
                warnings: vec![],
            })
        }
        "webcam-capture" => {
            if has_file_input(input) {
                let mut img = load(input, opts)?;
                if bool_or(input, "mirror", false) {
                    img = img.fliph();
                }
                if let Some(f) = str_field(input, &["filter"]) {
                    img = filter(&img, f, input);
                }
                let artifact =
                    art_with_options(&img, "webcam", &format, quality, bg, lossless, false)?;
                return Ok(ToolOutput {
                    result: json!({"width": img.width(), "height": img.height(), "captured": false}),
                    artifacts: vec![artifact],
                    warnings: vec![
                        "Image supplied by client; native CLI does not open a webcam".to_owned(),
                    ],
                });
            }
            Err(ToolError::new(
                ErrorCode::UnsupportedFormat,
                "native CLI does not open a webcam; client must supply an image",
            )
            .hint("Use `path`/`file_base64` to process a captured image."))
        }
        "images-to-gif" | "extract-gif-frames" => {
            if slug == "extract-gif-frames" {
                let data = bytes(input, opts)?;
                let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(data))
                    .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                let mut frames = Vec::new();
                let mut delays_ms = Vec::new();
                let mut total_ms = 0u64;
                for frame in decoder.into_frames().take(500) {
                    let frame =
                        frame.map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                    let (numer, denom) = frame.delay().numer_denom_ms();
                    let d_ms = u64::from(numer) / u64::from(denom.max(1));
                    delays_ms.push(d_ms);
                    total_ms += d_ms;
                    let mut buf = Vec::new();
                    DynamicImage::ImageRgba8(frame.into_buffer())
                        .write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Png)
                        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                    frames.push(Artifact::new(
                        format!("frame-{:03}.png", frames.len()),
                        "image/png",
                        buf,
                    ));
                }
                let count = frames.len();
                if count > 1 && bool_or(input, "zip", false) {
                    let entries: Vec<(String, Vec<u8>)> = frames
                        .iter()
                        .map(|a| (a.filename.clone(), a.bytes.clone()))
                        .collect();
                    frames.push(make_zip_artifact("frames.zip", &entries)?);
                }
                return Ok(ToolOutput {
                    result: json!({
                        "frames": count,
                        "delays_ms": delays_ms,
                        "total_duration_ms": total_ms,
                    }),
                    artifacts: frames,
                    warnings: vec![],
                });
            }

            let frames = input
                .get("files")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if frames.is_empty() {
                return Err(ToolError::field("files", "at least one image is required"));
            }
            let default_delay = if let Some(ms) = input.get("delay_ms").and_then(Value::as_u64) {
                (ms / 10).clamp(1, 65535) as u16
            } else {
                u64_or(input, "delay", 100).clamp(1, 65535) as u16
            };
            let per_frame_delays: Vec<u16> = input
                .get("delays")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|v| {
                            (v.as_u64().unwrap_or(u64::from(default_delay) * 10) / 10)
                                .clamp(1, 65535) as u16
                        })
                        .collect()
                })
                .unwrap_or_default();
            let ping_pong = bool_or(input, "ping_pong", false);
            let loop_count = input.get("loop_count").and_then(Value::as_u64);
            let colors = u64_or(input, "colors", 256).clamp(16, 256);
            let speed = if colors <= 64 {
                20
            } else if colors <= 128 {
                12
            } else {
                5
            };

            let mut loaded: Vec<(DynamicImage, u16)> = Vec::new();
            for (idx, f) in frames.iter().take(500).enumerate() {
                let im = load(f, opts)?;
                let d = per_frame_delays.get(idx).copied().unwrap_or(default_delay);
                loaded.push((im, d));
            }
            if ping_pong && loaded.len() > 2 {
                let rev: Vec<(DynamicImage, u16)> = loaded[1..loaded.len() - 1]
                    .iter()
                    .rev()
                    .map(|(im, d)| (im.clone(), *d))
                    .collect();
                loaded.extend(rev);
            }
            let (first_w, first_h) = loaded[0].0.dimensions();
            let tw = input
                .get("width")
                .and_then(Value::as_u64)
                .map_or(first_w, |v| v.clamp(1, 4096) as u32);
            let th = input
                .get("height")
                .and_then(Value::as_u64)
                .map_or(first_h, |v| v.clamp(1, 4096) as u32);
            if tw == 0 || th == 0 || tw > 4096 || th > 4096 {
                return Err(ToolError::new(
                    ErrorCode::TooLarge,
                    "GIF frame dimensions must be in 1..=4096",
                ));
            }
            let mut buf = Vec::new();
            {
                let mut enc = gif::Encoder::new(&mut buf, tw as u16, th as u16, &[])
                    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                let repeat = match loop_count {
                    Some(0) | None => gif::Repeat::Infinite,
                    Some(n) => gif::Repeat::Finite(n.min(u64::from(u16::MAX)) as u16),
                };
                enc.set_repeat(repeat)
                    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                for (im, d) in loaded {
                    let fitted = if im.dimensions() != (tw, th) {
                        fit_contain_pad(
                            &im,
                            tw,
                            th,
                            FilterType::Lanczos3,
                            Rgba([0, 0, 0, 0]),
                            false,
                        )
                    } else {
                        im
                    };
                    let rgba = fitted.to_rgba8();
                    let mut frame = gif::Frame::from_rgba_speed(
                        tw as u16,
                        th as u16,
                        &mut rgba.into_raw(),
                        speed,
                    );
                    frame.delay = d;
                    enc.write_frame(&frame)
                        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                }
            }
            Ok(ToolOutput {
                result: json!({"bytes": buf.len(), "width": tw, "height": th}),
                artifacts: vec![Artifact::new("animation.gif", "image/gif", buf)],
                warnings: vec![],
            })
        }
        _ => Err(ToolError::new(
            ErrorCode::Internal,
            format!("unexpected transform/bg op `{slug}`"),
        )),
    }
}
