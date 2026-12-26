//! Image filters, film presets, color-dodge sketch, Machado-2009 CVD + Lab ΔE, and multi-op photo editor.

use super::helpers::*;
use crate::common::*;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use omni_utility_core::{ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::{json, Value};

pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-9 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min).max(1e-9)
    } else {
        d / (max + min).max(1e-9)
    };
    let h = if (max - r).abs() < 1e-9 {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if (max - g).abs() < 1e-9 {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    (h.rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = if hp < 1.0 {
        (c, x, 0.0)
    } else if hp < 2.0 {
        (x, c, 0.0)
    } else if hp < 3.0 {
        (0.0, c, x)
    } else if hp < 4.0 {
        (0.0, x, c)
    } else if hp < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = l - c / 2.0;
    (
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

#[inline]
pub fn apply_pixel<F: Fn(u8, u8, u8) -> (u8, u8, u8)>(img: &DynamicImage, f: F) -> DynamicImage {
    let mut out = img.to_rgba8();
    for p in out.pixels_mut() {
        let (r, g, b) = f(p[0], p[1], p[2]);
        p[0] = r;
        p[1] = g;
        p[2] = b;
    }
    out.into()
}

#[inline]
fn srgb_to_linear(u: f64) -> f64 {
    if u <= 0.04045 {
        u / 12.92
    } else {
        ((u + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(u: f64) -> f64 {
    let c = u.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Machado (2009) linear-RGB CVD matrix for all 8 CVD types interpolated by `severity` (`0.0..=1.0`).
fn machado_matrix(kind: &str, severity: f64) -> (&'static str, [[f64; 3]; 3]) {
    let k = kind.trim().to_ascii_lowercase();
    let sev = severity.clamp(0.0, 1.0);
    let (canonical, base, eff_sev): (&str, [[f64; 3]; 3], f64) = match k.as_str() {
        "protanopia" => (
            "protanopia",
            [
                [0.152286, 1.052583, -0.204868],
                [0.114503, 0.786281, 0.099216],
                [-0.003882, -0.048116, 1.051998],
            ],
            sev,
        ),
        "protanomaly" => (
            "protanomaly",
            [
                [0.152286, 1.052583, -0.204868],
                [0.114503, 0.786281, 0.099216],
                [-0.003882, -0.048116, 1.051998],
            ],
            sev,
        ),
        "deuteranomaly" => (
            "deuteranomaly",
            [
                [0.367322, 0.860646, -0.227968],
                [0.280085, 0.672501, 0.047413],
                [-0.011820, 0.042940, 0.968881],
            ],
            sev,
        ),
        "tritanopia" => (
            "tritanopia",
            [
                [1.255528, -0.076749, -0.178779],
                [-0.078411, 0.930809, 0.147602],
                [0.004733, 0.691367, 0.303900],
            ],
            sev,
        ),
        "tritanomaly" => (
            "tritanomaly",
            [
                [1.255528, -0.076749, -0.178779],
                [-0.078411, 0.930809, 0.147602],
                [0.004733, 0.691367, 0.303900],
            ],
            sev,
        ),
        "achromatopsia" => (
            "achromatopsia",
            [
                [0.2126, 0.7152, 0.0722],
                [0.2126, 0.7152, 0.0722],
                [0.2126, 0.7152, 0.0722],
            ],
            sev,
        ),
        "achromatomaly" => (
            "achromatomaly",
            [
                [0.2126, 0.7152, 0.0722],
                [0.2126, 0.7152, 0.0722],
                [0.2126, 0.7152, 0.0722],
            ],
            sev,
        ),
        _ => (
            "deuteranopia",
            [
                [0.367322, 0.860646, -0.227968],
                [0.280085, 0.672501, 0.047413],
                [-0.011820, 0.042940, 0.968881],
            ],
            sev,
        ),
    };
    let mut m = [[0.0_f64; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            let id = if r == c { 1.0 } else { 0.0 };
            m[r][c] = id * (1.0 - eff_sev) + base[r][c] * eff_sev;
        }
    }
    (canonical, m)
}

#[inline]
fn simulate_cvd_rgb(r: u8, g: u8, b: u8, m: &[[f64; 3]; 3]) -> (u8, u8, u8) {
    let lr = srgb_to_linear(f64::from(r) / 255.0);
    let lg = srgb_to_linear(f64::from(g) / 255.0);
    let lb = srgb_to_linear(f64::from(b) / 255.0);
    let sr = linear_to_srgb(m[0][0] * lr + m[0][1] * lg + m[0][2] * lb);
    let sg = linear_to_srgb(m[1][0] * lr + m[1][1] * lg + m[1][2] * lb);
    let sb = linear_to_srgb(m[2][0] * lr + m[2][1] * lg + m[2][2] * lb);
    (
        (sr * 255.0).round().clamp(0.0, 255.0) as u8,
        (sg * 255.0).round().clamp(0.0, 255.0) as u8,
        (sb * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn srgb_to_lab(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let lr = srgb_to_linear(f64::from(r) / 255.0);
    let lg = srgb_to_linear(f64::from(g) / 255.0);
    let lb = srgb_to_linear(f64::from(b) / 255.0);
    // D65 sRGB -> XYZ
    let x = (0.4124564 * lr + 0.3575761 * lg + 0.1804375 * lb) / 0.95047;
    let y = (0.2126729 * lr + 0.7151522 * lg + 0.0721750 * lb) / 1.00000;
    let z = (0.0193339 * lr + 0.1191920 * lg + 0.9503041 * lb) / 1.08883;
    let f = |t: f64| {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let fx = f(x);
    let fy = f(y);
    let fz = f(z);
    (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
}

fn delta_e_lab(c1: (u8, u8, u8), c2: (u8, u8, u8)) -> f64 {
    let (l1, a1, b1) = srgb_to_lab(c1.0, c1.1, c1.2);
    let (l2, a2, b2) = srgb_to_lab(c2.0, c2.1, c2.2);
    ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt()
}

const ALL_CVD_TYPES: [&str; 8] = [
    "protanopia",
    "protanomaly",
    "deuteranopia",
    "deuteranomaly",
    "tritanopia",
    "tritanomaly",
    "achromatopsia",
    "achromatomaly",
];

fn analyze_cvd_palette(
    palette: &[String],
    severity_override: Option<f64>,
    threshold: f64,
) -> Value {
    let parsed: Vec<(String, Rgba<u8>)> = palette
        .iter()
        .filter_map(|s| parse_color(s, 255).map(|c| (rgba_hex(c), c)))
        .collect();
    let mut conflicts = Vec::new();
    let mut per_type = serde_json::Map::new();
    for kind in ALL_CVD_TYPES {
        let default_sev = if kind.ends_with("omaly") { 0.6 } else { 1.0 };
        let sev = severity_override.unwrap_or(default_sev);
        let (_, m) = machado_matrix(kind, sev);
        let sim_colors: Vec<String> = parsed
            .iter()
            .map(|(_, c)| {
                let (sr, sg, sb) = simulate_cvd_rgb(c[0], c[1], c[2], &m);
                format!("#{sr:02x}{sg:02x}{sb:02x}")
            })
            .collect();
        let mut type_conflicts = Vec::new();
        for i in 0..parsed.len() {
            for j in (i + 1)..parsed.len() {
                let orig_de = delta_e_lab(
                    (parsed[i].1[0], parsed[i].1[1], parsed[i].1[2]),
                    (parsed[j].1[0], parsed[j].1[1], parsed[j].1[2]),
                );
                let sim_i = simulate_cvd_rgb(parsed[i].1[0], parsed[i].1[1], parsed[i].1[2], &m);
                let sim_j = simulate_cvd_rgb(parsed[j].1[0], parsed[j].1[1], parsed[j].1[2], &m);
                let sim_de = delta_e_lab(sim_i, sim_j);
                if sim_de < threshold && orig_de >= threshold {
                    let entry = json!({
                        "type": kind,
                        "a": parsed[i].0,
                        "b": parsed[j].0,
                        "sim_a": sim_colors[i],
                        "sim_b": sim_colors[j],
                        "delta_e_original": (orig_de * 100.0).round() / 100.0,
                        "delta_e": (sim_de * 100.0).round() / 100.0,
                    });
                    type_conflicts.push(entry.clone());
                    conflicts.push(entry);
                }
            }
        }
        per_type.insert(
            kind.to_owned(),
            json!({
                "colors": sim_colors,
                "conflict_count": type_conflicts.len(),
            }),
        );
    }
    json!({
        "palette": parsed.iter().map(|(h, _)| h.clone()).collect::<Vec<_>>(),
        "threshold": threshold,
        "conflicts": conflicts,
        "simulations": per_type,
    })
}

fn render_palette_cvd_card(palette: &[String], severity_override: Option<f64>) -> DynamicImage {
    let parsed: Vec<(String, Rgba<u8>)> = palette
        .iter()
        .filter_map(|s| parse_color(s, 255).map(|c| (rgba_hex(c), c)))
        .collect();
    let cols = parsed.len().max(1) as u32;
    let sw = 92u32;
    let sh = 42u32;
    let label_w = 160u32;
    let rows = 9u32; // Original + 8 CVD types
    let w = label_w + cols * sw + 24;
    let h = rows * (sh + 10) + 32;
    let mut canvas = RgbaImage::from_pixel(w, h, Rgba([248, 250, 252, 255]));
    let mut draw_row = |row_idx: u32, title: &str, m: Option<&[[f64; 3]; 3]>| {
        let y = 16 + row_idx * (sh + 10);
        if let Some(font) = NOTO_FONT.as_ref() {
            draw_text_alpha(
                &mut canvas,
                font,
                Rgba([30, 41, 59, 255]),
                16.0,
                (y + 12) as f32,
                14.0,
                title,
            );
        }
        for (i, (_, c)) in parsed.iter().enumerate() {
            let (rr, gg, bb) = match m {
                Some(mat) => simulate_cvd_rgb(c[0], c[1], c[2], mat),
                None => (c[0], c[1], c[2]),
            };
            let rx = label_w + i as u32 * sw;
            for py in y..(y + sh) {
                for px in rx..(rx + sw - 6) {
                    canvas.put_pixel(px, py, Rgba([rr, gg, bb, 255]));
                }
            }
        }
    };
    draw_row(0, "original", None);
    for (idx, kind) in ALL_CVD_TYPES.iter().enumerate() {
        let def = if kind.ends_with("omaly") { 0.6 } else { 1.0 };
        let (_, m) = machado_matrix(kind, severity_override.unwrap_or(def));
        draw_row(idx as u32 + 1, kind, Some(&m));
    }
    DynamicImage::ImageRgba8(canvas)
}

fn convolve(img: &DynamicImage, kernel: &[f32; 9]) -> DynamicImage {
    let src = img.to_rgba8();
    let (w, h) = src.dimensions();
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 3];
            for ky in 0..3 {
                for kx in 0..3 {
                    let px = (x as i32 + kx as i32 - 1).clamp(0, w as i32 - 1) as u32;
                    let py = (y as i32 + ky as i32 - 1).clamp(0, h as i32 - 1) as u32;
                    let p = src.get_pixel(px, py);
                    let k = kernel[ky * 3 + kx];
                    acc[0] += f32::from(p[0]) * k;
                    acc[1] += f32::from(p[1]) * k;
                    acc[2] += f32::from(p[2]) * k;
                }
            }
            out.put_pixel(
                x,
                y,
                Rgba([
                    acc[0].clamp(0.0, 255.0).round() as u8,
                    acc[1].clamp(0.0, 255.0).round() as u8,
                    acc[2].clamp(0.0, 255.0).round() as u8,
                    src.get_pixel(x, y)[3],
                ]),
            );
        }
    }
    out.into()
}

fn box_blur_rgba(src: &RgbaImage, radius: u32) -> RgbaImage {
    let r = radius.clamp(1, 40) as i32;
    let (w, h) = src.dimensions();
    let mut tmp = RgbaImage::new(w, h);
    let mut out = RgbaImage::new(w, h);
    let div = (2 * r + 1) as f32;
    for y in 0..h {
        for x in 0..w {
            let mut s = [0f32; 4];
            for dx in -r..=r {
                let sx = (x as i32 + dx).clamp(0, w as i32 - 1) as u32;
                let p = src.get_pixel(sx, y);
                for c in 0..4 {
                    s[c] += f32::from(p[c]);
                }
            }
            tmp.put_pixel(
                x,
                y,
                Rgba([
                    (s[0] / div).round() as u8,
                    (s[1] / div).round() as u8,
                    (s[2] / div).round() as u8,
                    (s[3] / div).round() as u8,
                ]),
            );
        }
    }
    for y in 0..h {
        for x in 0..w {
            let mut s = [0f32; 4];
            for dy in -r..=r {
                let sy = (y as i32 + dy).clamp(0, h as i32 - 1) as u32;
                let p = tmp.get_pixel(x, sy);
                for c in 0..4 {
                    s[c] += f32::from(p[c]);
                }
            }
            out.put_pixel(
                x,
                y,
                Rgba([
                    (s[0] / div).round() as u8,
                    (s[1] / div).round() as u8,
                    (s[2] / div).round() as u8,
                    (s[3] / div).round() as u8,
                ]),
            );
        }
    }
    out
}

fn dither_image(
    img: &DynamicImage,
    mode: &str,
    levels: usize,
    binary_threshold: Option<f64>,
    dark_col: Rgba<u8>,
    light_col: Rgba<u8>,
) -> DynamicImage {
    let src = img.to_rgba8();
    let (w, h) = src.dimensions();
    let mut out = src.clone();
    let lv = levels.clamp(2, 32) as f64;
    let is_binary = binary_threshold.is_some();
    let thresh = binary_threshold.unwrap_or(128.0);

    if mode == "ordered" || mode == "bayer" {
        const BAYER4: [[f64; 4]; 4] = [
            [0.0 / 16.0, 8.0 / 16.0, 2.0 / 16.0, 10.0 / 16.0],
            [12.0 / 16.0, 4.0 / 16.0, 14.0 / 16.0, 6.0 / 16.0],
            [3.0 / 16.0, 11.0 / 16.0, 1.0 / 16.0, 9.0 / 16.0],
            [15.0 / 16.0, 7.0 / 16.0, 13.0 / 16.0, 5.0 / 16.0],
        ];
        for (x, y, p) in out.enumerate_pixels_mut() {
            let b = BAYER4[(y as usize) & 3][(x as usize) & 3] - 0.5;
            if is_binary {
                let yv =
                    0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2]);
                let pick = if yv + b * 255.0 > thresh {
                    light_col
                } else {
                    dark_col
                };
                *p = Rgba([pick[0], pick[1], pick[2], p[3]]);
            } else {
                let q = |v: u8| {
                    let norm = f64::from(v) / 255.0 + b / (lv - 1.0);
                    let step = (norm * (lv - 1.0)).round().clamp(0.0, lv - 1.0);
                    (step / (lv - 1.0) * 255.0).round().clamp(0.0, 255.0) as u8
                };
                *p = Rgba([q(p[0]), q(p[1]), q(p[2]), p[3]]);
            }
        }
        return out.into();
    }

    // Error diffusion: Floyd-Steinberg or Atkinson
    let is_atkinson = mode == "atkinson";
    let mut buf: Vec<[f64; 3]> = src
        .pixels()
        .map(|p| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])])
        .collect();

    let fs_weights: [(i32, i32, f64); 4] = [
        (1, 0, 7.0 / 16.0),
        (-1, 1, 3.0 / 16.0),
        (0, 1, 5.0 / 16.0),
        (1, 1, 1.0 / 16.0),
    ];
    let atk_weights: [(i32, i32, f64); 6] = [
        (1, 0, 1.0 / 8.0),
        (2, 0, 1.0 / 8.0),
        (-1, 1, 1.0 / 8.0),
        (0, 1, 1.0 / 8.0),
        (1, 1, 1.0 / 8.0),
        (0, 2, 1.0 / 8.0),
    ];
    let weights: &[(i32, i32, f64)] = if is_atkinson {
        &atk_weights
    } else {
        &fs_weights
    };

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let old = buf[idx];
            let alpha = src.get_pixel(x, y)[3];
            let (new_rgb, err) = if is_binary {
                let yv = 0.299 * old[0] + 0.587 * old[1] + 0.114 * old[2];
                let pick = if yv > thresh { light_col } else { dark_col };
                let nr = f64::from(pick[0]);
                let ng = f64::from(pick[1]);
                let nb = f64::from(pick[2]);
                (
                    [pick[0], pick[1], pick[2]],
                    [old[0] - nr, old[1] - ng, old[2] - nb],
                )
            } else {
                let q = |v: f64| {
                    let step = (v.clamp(0.0, 255.0) / 255.0 * (lv - 1.0)).round();
                    (step / (lv - 1.0) * 255.0).clamp(0.0, 255.0)
                };
                let nr = q(old[0]);
                let ng = q(old[1]);
                let nb = q(old[2]);
                (
                    [nr.round() as u8, ng.round() as u8, nb.round() as u8],
                    [old[0] - nr, old[1] - ng, old[2] - nb],
                )
            };
            out.put_pixel(x, y, Rgba([new_rgb[0], new_rgb[1], new_rgb[2], alpha]));
            for &(dx, dy, weight) in weights {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx >= 0 && nx < w as i32 && ny >= 0 && ny < h as i32 {
                    let nidx = (ny as u32 * w + nx as u32) as usize;
                    for c in 0..3 {
                        buf[nidx][c] += err[c] * weight;
                    }
                }
            }
        }
    }
    out.into()
}

fn apply_film_preset(img: &DynamicImage, preset: &str, input: &Value) -> Option<DynamicImage> {
    let p = preset.trim().to_ascii_lowercase();
    let intensity = f64_or(input, "intensity", 1.0).clamp(0.0, 1.0);
    let filtered = match p.as_str() {
        "vintage" | "co-dien" | "phim-cu" => {
            let toned = apply_pixel(img, |r, g, b| {
                let (mut h, mut s, mut l) = rgb_to_hsl(r, g, b);
                s = (s * 0.78).clamp(0.0, 1.0);
                l = (l * 0.92 + 0.05).clamp(0.0, 1.0);
                h = (h + 6.0).rem_euclid(360.0);
                let (rr, gg, bb) = hsl_to_rgb(h, s, l);
                (
                    (f64::from(rr) * 1.05 + 12.0).clamp(0.0, 255.0) as u8,
                    (f64::from(gg) * 1.01 + 6.0).clamp(0.0, 255.0) as u8,
                    (f64::from(bb) * 0.88 + 14.0).clamp(0.0, 255.0) as u8,
                )
            });
            apply_vignette(&toned, 0.35, 0.5, 1.2, Rgba([20, 12, 4, 255]))
        }
        "warm" | "am" | "hoang-hon" | "sunset" => apply_pixel(img, |r, g, b| {
            (
                (f64::from(r) * 1.12 + 10.0).clamp(0.0, 255.0) as u8,
                (f64::from(g) * 1.03 + 3.0).clamp(0.0, 255.0) as u8,
                (f64::from(b) * 0.86).clamp(0.0, 255.0) as u8,
            )
        }),
        "cool" | "lanh" | "dem-xanh" => apply_pixel(img, |r, g, b| {
            (
                (f64::from(r) * 0.86).clamp(0.0, 255.0) as u8,
                (f64::from(g) * 1.02 + 2.0).clamp(0.0, 255.0) as u8,
                (f64::from(b) * 1.14 + 12.0).clamp(0.0, 255.0) as u8,
            )
        }),
        "moody" | "matte" => {
            let toned = apply_pixel(img, |r, g, b| {
                let (h, s, l) = rgb_to_hsl(r, g, b);
                let nl = (l * 0.84 + 0.08).clamp(0.0, 1.0);
                let (rr, gg, bb) = hsl_to_rgb(h, (s * 0.65).clamp(0.0, 1.0), nl);
                (
                    (f64::from(rr) * 0.96).clamp(0.0, 255.0) as u8,
                    (f64::from(gg) * 0.98).clamp(0.0, 255.0) as u8,
                    (f64::from(bb) * 1.04 + 6.0).clamp(0.0, 255.0) as u8,
                )
            });
            apply_vignette(&toned, 0.45, 0.45, 1.0, Rgba([0, 0, 0, 255]))
        }
        "vibrant" | "ruc-ro" => apply_pixel(img, |r, g, b| {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            let ns = (s * 1.42).clamp(0.0, 1.0);
            let nl = (0.5 + (l - 0.5) * 1.14).clamp(0.0, 1.0);
            hsl_to_rgb(h, ns, nl)
        }),
        "faded" | "bac" => apply_pixel(img, |r, g, b| {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            let nl = (l * 0.72 + 0.14).clamp(0.0, 1.0);
            hsl_to_rgb(h, (s * 0.68).clamp(0.0, 1.0), nl)
        }),
        "noir" => {
            let bw = apply_pixel(img, |r, g, b| {
                let y =
                    (0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b)) / 255.0;
                // S-curve contrast
                let s = ((y - 0.5) * 1.55 + 0.5).clamp(0.0, 1.0);
                let v = (s * 255.0).round() as u8;
                (v, v, v)
            });
            apply_vignette(&bw, 0.55, 0.4, 1.0, Rgba([0, 0, 0, 255]))
        }
        "dramatic" => apply_pixel(img, |r, g, b| {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            let nl = (0.5 + (l - 0.5) * 1.45).clamp(0.0, 1.0);
            let ns = (s * 0.85).clamp(0.0, 1.0);
            let (rr, gg, bb) = hsl_to_rgb(h, ns, nl);
            (rr, gg, (f64::from(bb) * 1.05).clamp(0.0, 255.0) as u8)
        }),
        "pastel" => apply_pixel(img, |r, g, b| {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            let nl = (l * 0.75 + 0.22).clamp(0.0, 1.0);
            let ns = (s * 0.72).clamp(0.0, 1.0);
            hsl_to_rgb(h, ns, nl)
        }),
        "cyberpunk" => apply_pixel(img, |r, g, b| {
            let y = (0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b)) / 255.0;
            // Neon cyan shadows -> magenta/violet highlights
            let (sr, sg, sb) = if y < 0.5 {
                let t = y * 2.0;
                (
                    blend_scalar(16, 40, t),
                    blend_scalar(24, 210, t),
                    blend_scalar(72, 235, t),
                )
            } else {
                let t = (y - 0.5) * 2.0;
                (
                    blend_scalar(140, 255, t),
                    blend_scalar(40, 80, t),
                    blend_scalar(210, 225, t),
                )
            };
            (
                blend_scalar(r, sr, 0.65),
                blend_scalar(g, sg, 0.65),
                blend_scalar(b, sb, 0.65),
            )
        }),
        _ => return None,
    };

    if (intensity - 1.0).abs() < 1e-4 {
        Some(filtered)
    } else {
        let orig = img.to_rgba8();
        let mut out = filtered.to_rgba8();
        for (po, pf) in orig.pixels().zip(out.pixels_mut()) {
            pf[0] = blend_scalar(po[0], pf[0], intensity);
            pf[1] = blend_scalar(po[1], pf[1], intensity);
            pf[2] = blend_scalar(po[2], pf[2], intensity);
        }
        Some(out.into())
    }
}

fn apply_vignette(
    img: &DynamicImage,
    strength: f64,
    size: f64,
    feather: f64,
    color: Rgba<u8>,
) -> DynamicImage {
    let mut out = img.to_rgba8();
    let (w, h) = out.dimensions();
    let cx = w as f64 / 2.0;
    let cy = h as f64 / 2.0;
    let maxd = (cx * cx + cy * cy).sqrt().max(1.0);
    let start = (1.0 - size).clamp(0.0, 0.95);
    for (x, y, p) in out.enumerate_pixels_mut() {
        let d = (((x as f64 - cx).powi(2) + (y as f64 - cy).powi(2)).sqrt() / maxd).clamp(0.0, 1.0);
        let t = if d <= start {
            0.0
        } else {
            (((d - start) / (1.0 - start).max(0.05)).clamp(0.0, 1.0)).powf(feather.max(0.2))
                * strength
        };
        p[0] = blend_scalar(p[0], color[0], t);
        p[1] = blend_scalar(p[1], color[1], t);
        p[2] = blend_scalar(p[2], color[2], t);
    }
    out.into()
}

pub fn filter(img: &DynamicImage, op: &str, input: &Value) -> DynamicImage {
    if let Some(film) = apply_film_preset(img, op, input) {
        return film;
    }
    match op {
        "effects" | "filters" => {
            let sub =
                str_field(input, &["preset", "effect", "filter", "initial"]).unwrap_or("grayscale");
            filter(img, sub, input)
        }
        "grayscale" | "den-trang" => {
            let method = str_field(input, &["method"]).unwrap_or("luma");
            let amount = f64_or(input, "amount", 1.0).clamp(0.0, 1.0);
            apply_pixel(img, |r, g, b| {
                let y = match method {
                    "average" => (f64::from(r) + f64::from(g) + f64::from(b)) / 3.0,
                    "lightness" => {
                        let mx = f64::from(r.max(g).max(b));
                        let mn = f64::from(r.min(g).min(b));
                        (mx + mn) * 0.5
                    }
                    "red" => f64::from(r),
                    "green" => f64::from(g),
                    "blue" => f64::from(b),
                    _ => 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b),
                }
                .round()
                .clamp(0.0, 255.0) as u8;
                (
                    blend_scalar(r, y, amount),
                    blend_scalar(g, y, amount),
                    blend_scalar(b, y, amount),
                )
            })
        }
        "sepia" | "co-dien-sepia" => {
            let amount = f64_or(input, "amount", 1.0).clamp(0.0, 1.0);
            apply_pixel(img, |r, g, b| {
                let (rf, gf, bf) = (f64::from(r), f64::from(g), f64::from(b));
                let sr = (0.393 * rf + 0.769 * gf + 0.189 * bf).min(255.0) as u8;
                let sg = (0.349 * rf + 0.686 * gf + 0.168 * bf).min(255.0) as u8;
                let sb = (0.272 * rf + 0.534 * gf + 0.131 * bf).min(255.0) as u8;
                (
                    blend_scalar(r, sr, amount),
                    blend_scalar(g, sg, amount),
                    blend_scalar(b, sb, amount),
                )
            })
        }
        "invert" => {
            let amount = f64_or(input, "amount", 1.0).clamp(0.0, 1.0);
            apply_pixel(img, |r, g, b| {
                (
                    blend_scalar(r, 255 - r, amount),
                    blend_scalar(g, 255 - g, amount),
                    blend_scalar(b, 255 - b, amount),
                )
            })
        }
        "blur" => {
            let sigma = f64_or(input, "radius", 3.0).clamp(0.1, 50.0) as f32;
            let kind = str_field(input, &["kind", "method"]).unwrap_or("gaussian");
            if kind == "box" {
                box_blur_rgba(&img.to_rgba8(), sigma.round().max(1.0) as u32).into()
            } else {
                imageproc::filter::gaussian_blur_f32(&img.to_rgba8(), sigma).into()
            }
        }
        "sharpen" => {
            // Unsharp mask: orig + amount * (orig - blur)
            let amount = f64_or(input, "amount", 1.2).clamp(0.1, 5.0) as f32;
            let radius = f64_or(input, "radius", 1.5).clamp(0.3, 15.0) as f32;
            let threshold = f64_or(input, "threshold", 0.0).clamp(0.0, 64.0) as f32;
            let src = img.to_rgba8();
            let blurred = imageproc::filter::gaussian_blur_f32(&src, radius);
            let mut out = src.clone();
            for (po, (pb, dst)) in src.pixels().zip(blurred.pixels().zip(out.pixels_mut())) {
                for c in 0..3 {
                    let diff = f32::from(po[c]) - f32::from(pb[c]);
                    if diff.abs() >= threshold {
                        dst[c] = (f32::from(po[c]) + amount * diff).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
            out.into()
        }
        "emboss" => {
            let angle = f64_or(input, "angle", 135.0).to_radians() as f32;
            let strength = f64_or(input, "strength", 1.5).clamp(0.2, 5.0) as f32;
            let keep_color = bool_or(input, "color", false);
            let dx = angle.cos();
            let dy = angle.sin();
            let src = img.to_rgba8();
            let (w, h) = src.dimensions();
            let mut out = RgbaImage::new(w, h);
            let kx = [-dx, 0.0, dx, -dx * 2.0, 0.0, dx * 2.0, -dx, 0.0, dx];
            let ky = [-dy, -dy * 2.0, -dy, 0.0, 0.0, 0.0, dy, dy * 2.0, dy];
            for y in 0..h {
                for x in 0..w {
                    let mut sum = [0f32; 3];
                    for j in 0..3 {
                        for i in 0..3 {
                            let px = (x as i32 + i as i32 - 1).clamp(0, w as i32 - 1) as u32;
                            let py = (y as i32 + j as i32 - 1).clamp(0, h as i32 - 1) as u32;
                            let p = src.get_pixel(px, py);
                            let k = (kx[j * 3 + i] + ky[j * 3 + i]) * strength * 0.5;
                            sum[0] += f32::from(p[0]) * k;
                            sum[1] += f32::from(p[1]) * k;
                            sum[2] += f32::from(p[2]) * k;
                        }
                    }
                    let orig = src.get_pixel(x, y);
                    if keep_color {
                        let relief = (sum[0] + sum[1] + sum[2]) / 3.0;
                        out.put_pixel(
                            x,
                            y,
                            Rgba([
                                (f32::from(orig[0]) + relief).round().clamp(0.0, 255.0) as u8,
                                (f32::from(orig[1]) + relief).round().clamp(0.0, 255.0) as u8,
                                (f32::from(orig[2]) + relief).round().clamp(0.0, 255.0) as u8,
                                orig[3],
                            ]),
                        );
                    } else {
                        let lum = (sum[0] * 0.299 + sum[1] * 0.587 + sum[2] * 0.114 + 128.0)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        out.put_pixel(x, y, Rgba([lum, lum, lum, orig[3]]));
                    }
                }
            }
            out.into()
        }
        "edges" => {
            let method = str_field(input, &["method"]).unwrap_or("sobel");
            let strength = f64_or(input, "strength", 1.0).clamp(0.1, 5.0) as f32;
            let threshold = input.get("threshold").and_then(Value::as_f64);
            let invert = bool_or(input, "invert", false);
            let keep_color = bool_or(input, "color", false);
            let src = img.to_rgba8();
            let (w, h) = src.dimensions();
            if method == "laplacian" {
                let gray = apply_pixel(img, |r, g, b| {
                    let y = (0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b))
                        .round() as u8;
                    (y, y, y)
                });
                let mut res = convolve(
                    &gray,
                    &[-1.0, -1.0, -1.0, -1.0, 8.0, -1.0, -1.0, -1.0, -1.0],
                )
                .to_rgba8();
                if invert {
                    for p in res.pixels_mut() {
                        p[0] = 255 - p[0];
                        p[1] = 255 - p[1];
                        p[2] = 255 - p[2];
                    }
                }
                return res.into();
            }
            // Sobel or Prewitt gradient magnitude
            let (kx, ky): ([f32; 9], [f32; 9]) = if method == "prewitt" {
                (
                    [-1.0, 0.0, 1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0],
                    [-1.0, -1.0, -1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                )
            } else {
                (
                    [-1.0, 0.0, 1.0, -2.0, 0.0, 2.0, -1.0, 0.0, 1.0],
                    [-1.0, -2.0, -1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 1.0],
                )
            };
            let mut out = RgbaImage::new(w, h);
            for y in 0..h {
                for x in 0..w {
                    let mut gx = [0f32; 3];
                    let mut gy = [0f32; 3];
                    for j in 0..3 {
                        for i in 0..3 {
                            let px = (x as i32 + i as i32 - 1).clamp(0, w as i32 - 1) as u32;
                            let py = (y as i32 + j as i32 - 1).clamp(0, h as i32 - 1) as u32;
                            let p = src.get_pixel(px, py);
                            let idx = j * 3 + i;
                            for c in 0..3 {
                                gx[c] += f32::from(p[c]) * kx[idx];
                                gy[c] += f32::from(p[c]) * ky[idx];
                            }
                        }
                    }
                    let orig = src.get_pixel(x, y);
                    let mag = |c: usize| {
                        ((gx[c] * gx[c] + gy[c] * gy[c]).sqrt() * strength).clamp(0.0, 255.0)
                    };
                    if keep_color {
                        let mut r = mag(0);
                        let mut g = mag(1);
                        let mut b = mag(2);
                        if let Some(th) = threshold {
                            r = if f64::from(r) > th { 255.0 } else { 0.0 };
                            g = if f64::from(g) > th { 255.0 } else { 0.0 };
                            b = if f64::from(b) > th { 255.0 } else { 0.0 };
                        }
                        let (mut ru, mut gu, mut bu) =
                            (r.round() as u8, g.round() as u8, b.round() as u8);
                        if invert {
                            ru = 255 - ru;
                            gu = 255 - gu;
                            bu = 255 - bu;
                        }
                        out.put_pixel(x, y, Rgba([ru, gu, bu, orig[3]]));
                    } else {
                        let gx_l = gx[0] * 0.299 + gx[1] * 0.587 + gx[2] * 0.114;
                        let gy_l = gy[0] * 0.299 + gy[1] * 0.587 + gy[2] * 0.114;
                        let mut m =
                            ((gx_l * gx_l + gy_l * gy_l).sqrt() * strength).clamp(0.0, 255.0);
                        if let Some(th) = threshold {
                            m = if f64::from(m) > th { 255.0 } else { 0.0 };
                        }
                        let mut v = m.round() as u8;
                        if invert {
                            v = 255 - v;
                        }
                        out.put_pixel(x, y, Rgba([v, v, v, orig[3]]));
                    }
                }
            }
            out.into()
        }
        "posterize" => {
            let levels = u64_or(input, "levels", 4).clamp(2, 32) as usize;
            let dither = str_field(input, &["dither", "method"]).unwrap_or("none");
            if dither != "none" {
                return dither_image(
                    img,
                    dither,
                    levels,
                    None,
                    Rgba([0, 0, 0, 255]),
                    Rgba([255, 255, 255, 255]),
                );
            }
            let lv = levels as f64;
            apply_pixel(img, move |r, g, b| {
                let q = |v: u8| {
                    let step = (f64::from(v) / 255.0 * (lv - 1.0)).round();
                    (step / (lv - 1.0) * 255.0).round().clamp(0.0, 255.0) as u8
                };
                (q(r), q(g), q(b))
            })
        }
        "solarize" => {
            let t = f64_or(input, "threshold", 128.0);
            apply_pixel(img, move |r, g, b| {
                (
                    if f64::from(r) > t { 255 - r } else { r },
                    if f64::from(g) > t { 255 - g } else { g },
                    if f64::from(b) > t { 255 - b } else { b },
                )
            })
        }
        "threshold" => {
            let t = f64_or(input, "threshold", 128.0).clamp(0.0, 255.0);
            let dither = str_field(input, &["dither", "method"]).unwrap_or("none");
            let dark = hex_rgba(str_field(input, &["dark"]).unwrap_or("#000000"), 255);
            let light = hex_rgba(str_field(input, &["light"]).unwrap_or("#ffffff"), 255);
            if dither != "none" {
                return dither_image(img, dither, 2, Some(t), dark, light);
            }
            apply_pixel(img, move |r, g, b| {
                let y = 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
                if y > t {
                    (light[0], light[1], light[2])
                } else {
                    (dark[0], dark[1], dark[2])
                }
            })
        }
        "duotone" => {
            let preset = str_field(input, &["preset"]).unwrap_or("");
            let (def_dark, def_light) = match preset {
                "cyber" => ("#0f172a", "#38bdf8"),
                "berry" => ("#3b0764", "#fb7185"),
                "emerald" => ("#022c22", "#34d399"),
                _ => ("#112244", "#ffcc66"),
            };
            let dark = str_field(input, &["dark"]).unwrap_or(def_dark);
            let light = str_field(input, &["light"]).unwrap_or(def_light);
            let contrast = f64_or(input, "contrast", 1.0).clamp(0.5, 2.5);
            let d = hex_rgba(dark, 255);
            let l = hex_rgba(light, 255);
            apply_pixel(img, move |r, g, b| {
                let raw_y =
                    (0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b)) / 255.0;
                let y = (0.5 + (raw_y - 0.5) * contrast).clamp(0.0, 1.0);
                (
                    blend_scalar(d[0], l[0], y),
                    blend_scalar(d[1], l[1], y),
                    blend_scalar(d[2], l[2], y),
                )
            })
        }
        "hue" => {
            let shift = f64_or(input, "degrees", 30.0);
            let sat_adj = f64_or(input, "saturation", 0.0).clamp(-100.0, 100.0) / 100.0;
            let light_adj = f64_or(input, "lightness", 0.0).clamp(-100.0, 100.0) / 100.0;
            apply_pixel(img, move |r, g, b| {
                let (h, s, l) = rgb_to_hsl(r, g, b);
                let nh = (h + shift).rem_euclid(360.0);
                let ns = if sat_adj >= 0.0 {
                    s + (1.0 - s) * sat_adj
                } else {
                    s * (1.0 + sat_adj)
                };
                let nl = if light_adj >= 0.0 {
                    l + (1.0 - l) * light_adj
                } else {
                    l * (1.0 + light_adj)
                };
                hsl_to_rgb(nh, ns.clamp(0.0, 1.0), nl.clamp(0.0, 1.0))
            })
        }
        "gamma" => {
            let g_all = f64_or(input, "gamma", 1.2).clamp(0.1, 5.0);
            let gr = f64_or(input, "gamma_r", g_all).clamp(0.1, 5.0);
            let gg = f64_or(input, "gamma_g", g_all).clamp(0.1, 5.0);
            let gb = f64_or(input, "gamma_b", g_all).clamp(0.1, 5.0);
            apply_pixel(img, move |r, g, b| {
                let f = |v: u8, gam: f64| {
                    (255.0 * (f64::from(v) / 255.0).powf(1.0 / gam))
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                (f(r, gr), f(g, gg), f(b, gb))
            })
        }
        "vignette" => {
            let strength = f64_or(input, "strength", 0.6).clamp(0.0, 1.0);
            let size = f64_or(input, "size", 0.5).clamp(0.05, 1.0);
            let feather = f64_or(input, "feather", 1.2).clamp(0.2, 4.0);
            let color = hex_rgba(str_field(input, &["color"]).unwrap_or("#000000"), 255);
            apply_vignette(img, strength, size, feather, color)
        }
        "grain" => {
            let amount = f64_or(input, "amount", 0.15).clamp(0.0, 1.0);
            let seed = u64_or(input, "seed", 7);
            let block = u64_or(input, "size", 1).clamp(1, 8) as u32;
            let mono = bool_or(input, "mono", true);
            let mut out = img.to_rgba8();
            let (w, h) = out.dimensions();
            for y in 0..h {
                for x in 0..w {
                    let bx = x / block;
                    let by = y / block;
                    let mut st = seed
                        ^ u64::from(bx).wrapping_mul(0x9e37_79b9_7f4a_7c15)
                        ^ u64::from(by).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                    let mut next_n = || {
                        st = st
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        ((st >> 33) as f64 / u32::MAX as f64 - 0.5) * 255.0 * amount
                    };
                    let p = out.get_pixel_mut(x, y);
                    if mono {
                        let n = next_n();
                        p[0] = (f64::from(p[0]) + n).round().clamp(0.0, 255.0) as u8;
                        p[1] = (f64::from(p[1]) + n).round().clamp(0.0, 255.0) as u8;
                        p[2] = (f64::from(p[2]) + n).round().clamp(0.0, 255.0) as u8;
                    } else {
                        p[0] = (f64::from(p[0]) + next_n()).round().clamp(0.0, 255.0) as u8;
                        p[1] = (f64::from(p[1]) + next_n()).round().clamp(0.0, 255.0) as u8;
                        p[2] = (f64::from(p[2]) + next_n()).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
            out.into()
        }
        "pixelate" => {
            let size = u64_or(input, "size", 12).clamp(2, 128) as u32;
            let (w, h) = img.dimensions();
            let small = img.resize_exact((w / size).max(1), (h / size).max(1), FilterType::Nearest);
            small.resize_exact(w, h, FilterType::Nearest)
        }
        "halftone" => {
            let cell = u64_or(input, "size", 6).clamp(2, 40) as u32;
            let color_mode = bool_or(input, "color", false);
            let ink = hex_rgba(
                str_field(input, &["ink", "color"]).unwrap_or("#000000"),
                255,
            );
            let paper = hex_rgba(
                str_field(input, &["paper", "background"]).unwrap_or("#ffffff"),
                255,
            );
            let src = img.to_rgba8();
            let (w, h) = src.dimensions();
            let mut out = RgbaImage::from_pixel(w, h, paper);
            for y in (0..h).step_by(cell as usize) {
                for x in (0..w).step_by(cell as usize) {
                    let mut sum_l = 0.0_f64;
                    let mut sum_rgb = [0.0_f64; 3];
                    let mut n = 0.0_f64;
                    for yy in y..(y + cell).min(h) {
                        for xx in x..(x + cell).min(w) {
                            let p = src.get_pixel(xx, yy);
                            sum_l += 0.299 * f64::from(p[0])
                                + 0.587 * f64::from(p[1])
                                + 0.114 * f64::from(p[2]);
                            sum_rgb[0] += f64::from(p[0]);
                            sum_rgb[1] += f64::from(p[1]);
                            sum_rgb[2] += f64::from(p[2]);
                            n += 1.0;
                        }
                    }
                    if n <= 0.0 {
                        continue;
                    }
                    let avg_l = sum_l / n;
                    let r = f64::from(cell) * (1.0 - avg_l / 255.0) * 0.55;
                    if r < 0.35 {
                        continue; // Leave pure white cells clean with zero stray dot
                    }
                    let dot_col = if color_mode {
                        Rgba([
                            (sum_rgb[0] / n).round().clamp(0.0, 255.0) as u8,
                            (sum_rgb[1] / n).round().clamp(0.0, 255.0) as u8,
                            (sum_rgb[2] / n).round().clamp(0.0, 255.0) as u8,
                            255,
                        ])
                    } else {
                        ink
                    };
                    let cx = x as f64 + f64::from(cell) * 0.5;
                    let cy = y as f64 + f64::from(cell) * 0.5;
                    for yy in y..(y + cell).min(h) {
                        for xx in x..(x + cell).min(w) {
                            let d = ((xx as f64 + 0.5 - cx).powi(2)
                                + (yy as f64 + 0.5 - cy).powi(2))
                            .sqrt();
                            let cov = (r + 0.5 - d).clamp(0.0, 1.0);
                            if cov > 0.0 {
                                let p = out.get_pixel_mut(xx, yy);
                                p[0] = blend_scalar(paper[0], dot_col[0], cov);
                                p[1] = blend_scalar(paper[1], dot_col[1], cov);
                                p[2] = blend_scalar(paper[2], dot_col[2], cov);
                            }
                        }
                    }
                }
            }
            out.into()
        }
        "sketch" => {
            // Color-dodge blend: base=gray, top=gaussian_blur(255 - gray)
            let radius = f64_or(input, "radius", 8.0).clamp(1.0, 40.0) as f32;
            let darkness = f64_or(input, "darkness", 1.0).clamp(0.4, 2.5);
            let colored = bool_or(input, "colored", false);
            let src = img.to_rgba8();
            let (w, h) = src.dimensions();
            let mut inv_img = RgbaImage::new(w, h);
            let mut luma = Vec::with_capacity((w * h) as usize);
            for (x, y, p) in src.enumerate_pixels() {
                let yv =
                    (0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2]))
                        .round()
                        .clamp(0.0, 255.0) as u8;
                luma.push(yv);
                let inv = 255 - yv;
                inv_img.put_pixel(x, y, Rgba([inv, inv, inv, p[3]]));
            }
            let blurred = imageproc::filter::gaussian_blur_f32(&inv_img, radius);
            let mut out = RgbaImage::new(w, h);
            for (idx, ((x, y, orig), bp)) in
                src.enumerate_pixels().zip(blurred.pixels()).enumerate()
            {
                let base = u32::from(luma[idx]);
                let blur_v = u32::from(bp[0]);
                let dodged = if blur_v >= 255 {
                    255.0
                } else {
                    ((base * 255) as f64 / f64::from(255 - blur_v)).min(255.0)
                };
                let pencil = (255.0 * (dodged / 255.0).powf(darkness))
                    .round()
                    .clamp(0.0, 255.0) as u8;
                if colored {
                    let (ch, cs, _) = rgb_to_hsl(orig[0], orig[1], orig[2]);
                    let (rr, gg, bb) =
                        hsl_to_rgb(ch, (cs * 0.85).clamp(0.0, 1.0), f64::from(pencil) / 255.0);
                    out.put_pixel(x, y, Rgba([rr, gg, bb, orig[3]]));
                } else {
                    out.put_pixel(x, y, Rgba([pencil, pencil, pencil, orig[3]]));
                }
            }
            out.into()
        }
        "colorize" => {
            // Proper HSL hue/saturation recolor preserving original luminance
            let color = hex_rgba(str_field(input, &["color"]).unwrap_or("#0f766e"), 255);
            let amount = f64_or(input, "amount", 0.75).clamp(0.0, 1.0);
            let (th, ts, _) = rgb_to_hsl(color[0], color[1], color[2]);
            let sat_scale = f64_or(input, "saturation", 1.0).clamp(0.0, 2.0);
            apply_pixel(img, move |r, g, b| {
                let (_, _, l) = rgb_to_hsl(r, g, b);
                let (cr, cg, cb) = hsl_to_rgb(th, (ts * sat_scale).clamp(0.0, 1.0), l);
                (
                    blend_scalar(r, cr, amount),
                    blend_scalar(g, cg, amount),
                    blend_scalar(b, cb, amount),
                )
            })
        }
        "colorblind" => {
            let kind = str_field(input, &["kind", "type"]).unwrap_or("deuteranopia");
            let def_sev = if kind.to_ascii_lowercase().ends_with("omaly") {
                0.6
            } else {
                1.0
            };
            let sev = input
                .get("severity")
                .and_then(Value::as_f64)
                .unwrap_or(def_sev);
            let (_, m) = machado_matrix(kind, sev);
            apply_pixel(img, move |r, g, b| simulate_cvd_rgb(r, g, b, &m))
        }
        _ => img.clone(),
    }
}

fn adjust_photo_op(cur: DynamicImage, op: &Value) -> DynamicImage {
    let name = op.get("op").and_then(Value::as_str).unwrap_or("");
    match name {
        "resize" => {
            let (iw, ih) = cur.dimensions();
            let req_w = op.get("width").and_then(Value::as_u64).filter(|&v| v > 0);
            let req_h = op.get("height").and_then(Value::as_u64).filter(|&v| v > 0);
            let (w, h) = match (req_w, req_h) {
                (Some(w), Some(h)) => (
                    w.clamp(1, MAX_IMG_DIM) as u32,
                    h.clamp(1, MAX_IMG_DIM) as u32,
                ),
                (Some(w), None) => {
                    let tw = w.clamp(1, MAX_IMG_DIM) as u32;
                    let th = ((f64::from(ih) * f64::from(tw) / f64::from(iw)).round() as u32)
                        .clamp(1, MAX_IMG_DIM as u32);
                    (tw, th)
                }
                (None, Some(h)) => {
                    let th = h.clamp(1, MAX_IMG_DIM) as u32;
                    let tw = ((f64::from(iw) * f64::from(th) / f64::from(ih)).round() as u32)
                        .clamp(1, MAX_IMG_DIM as u32);
                    (tw, th)
                }
                (None, None) => (iw, ih),
            };
            cur.resize_exact(w, h, FilterType::Lanczos3)
        }
        "crop" => {
            let x = (u64_or(op, "x", 0) as u32).min(cur.width().saturating_sub(1));
            let y = (u64_or(op, "y", 0) as u32).min(cur.height().saturating_sub(1));
            let w = (u64_or(op, "width", u64::from(cur.width())) as u32)
                .clamp(1, cur.width().saturating_sub(x).max(1));
            let h = (u64_or(op, "height", u64::from(cur.height())) as u32)
                .clamp(1, cur.height().saturating_sub(y).max(1));
            cur.crop_imm(x, y, w, h)
        }
        "rotate" => {
            let deg = op
                .get("angle_deg")
                .or_else(|| op.get("degrees"))
                .or_else(|| op.get("angle"))
                .and_then(Value::as_f64)
                .unwrap_or(90.0);
            super::transforms_bg::rotate_arbitrary(&cur, deg, "expand", None)
        }
        "flip" => {
            let axis = str_field(op, &["axis", "direction"]).unwrap_or("");
            if axis == "both" {
                cur.fliph().flipv()
            } else if axis == "vertical" || axis == "v" || bool_or(op, "vertical", false) {
                cur.flipv()
            } else {
                cur.fliph()
            }
        }
        "brightness" => {
            let v = f64_or(op, "value", f64_or(op, "amount", 0.0)).clamp(-100.0, 100.0) * 2.55;
            apply_pixel(&cur, move |r, g, b| {
                (
                    (f64::from(r) + v).round().clamp(0.0, 255.0) as u8,
                    (f64::from(g) + v).round().clamp(0.0, 255.0) as u8,
                    (f64::from(b) + v).round().clamp(0.0, 255.0) as u8,
                )
            })
        }
        "contrast" => {
            let c = f64_or(op, "value", f64_or(op, "amount", 0.0)).clamp(-100.0, 100.0);
            let f = (259.0 * (c * 2.55 + 255.0)) / (255.0 * (259.0 - c * 2.55).max(1.0));
            apply_pixel(&cur, move |r, g, b| {
                (
                    (f * (f64::from(r) - 128.0) + 128.0)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    (f * (f64::from(g) - 128.0) + 128.0)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    (f * (f64::from(b) - 128.0) + 128.0)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                )
            })
        }
        "exposure" => {
            let ev = f64_or(op, "value", f64_or(op, "ev", 0.0)).clamp(-3.0, 3.0);
            let gain = 2.0_f64.powf(ev);
            apply_pixel(&cur, move |r, g, b| {
                (
                    (f64::from(r) * gain).round().clamp(0.0, 255.0) as u8,
                    (f64::from(g) * gain).round().clamp(0.0, 255.0) as u8,
                    (f64::from(b) * gain).round().clamp(0.0, 255.0) as u8,
                )
            })
        }
        "highlights" | "shadows" => {
            let val = f64_or(op, "value", f64_or(op, "amount", 0.0)).clamp(-100.0, 100.0) / 100.0;
            let is_hi = name == "highlights";
            apply_pixel(&cur, move |r, g, b| {
                let y =
                    (0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b)) / 255.0;
                let w = if is_hi { y * y } else { (1.0 - y) * (1.0 - y) };
                let delta = val * w * 96.0;
                (
                    (f64::from(r) + delta).round().clamp(0.0, 255.0) as u8,
                    (f64::from(g) + delta).round().clamp(0.0, 255.0) as u8,
                    (f64::from(b) + delta).round().clamp(0.0, 255.0) as u8,
                )
            })
        }
        "saturation" | "vibrance" => {
            let val = f64_or(op, "value", f64_or(op, "amount", 0.0)).clamp(-100.0, 100.0) / 100.0;
            let is_vib = name == "vibrance";
            apply_pixel(&cur, move |r, g, b| {
                let (h, s, l) = rgb_to_hsl(r, g, b);
                let eff = if is_vib { val * (1.0 - s) } else { val };
                let ns = if eff >= 0.0 {
                    s + (1.0 - s) * eff
                } else {
                    s * (1.0 + eff)
                };
                hsl_to_rgb(h, ns.clamp(0.0, 1.0), l)
            })
        }
        "temperature" => {
            let val = f64_or(op, "value", f64_or(op, "amount", 0.0)).clamp(-100.0, 100.0) * 0.6;
            apply_pixel(&cur, move |r, g, b| {
                (
                    (f64::from(r) + val).round().clamp(0.0, 255.0) as u8,
                    g,
                    (f64::from(b) - val).round().clamp(0.0, 255.0) as u8,
                )
            })
        }
        "tint" => {
            let val = f64_or(op, "value", f64_or(op, "amount", 0.0)).clamp(-100.0, 100.0) * 0.5;
            apply_pixel(&cur, move |r, g, b| {
                (
                    (f64::from(r) + val * 0.5).round().clamp(0.0, 255.0) as u8,
                    (f64::from(g) - val).round().clamp(0.0, 255.0) as u8,
                    (f64::from(b) + val * 0.5).round().clamp(0.0, 255.0) as u8,
                )
            })
        }
        "hue" | "gamma" | "blur" | "sharpen" | "vignette" | "grain" => filter(&cur, name, op),
        "filter" => filter(
            &cur,
            op.get("filter")
                .or_else(|| op.get("preset"))
                .and_then(Value::as_str)
                .unwrap_or("grayscale"),
            op,
        ),
        _ => cur,
    }
}

pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let format = input_format(input, "png");
    let quality = input_quality(input, 82);
    let lossless = input_lossless(input);
    let bg = str_field(input, &["background", "bg"]).and_then(|s| parse_color(s, 255));

    if slug == "image-editor" {
        let mut cur = load(input, opts)?;
        let mut ops: Vec<Value> = input
            .get("operations")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        // Also support top-level adjustment sliders when operations array is omitted.
        if ops.is_empty() {
            for key in [
                "exposure",
                "brightness",
                "contrast",
                "highlights",
                "shadows",
                "saturation",
                "vibrance",
                "temperature",
                "tint",
                "hue",
                "gamma",
                "blur",
                "sharpen",
                "vignette",
                "grain",
            ] {
                if let Some(v) = input.get(key) {
                    if v.is_number() {
                        ops.push(json!({ "op": key, "value": v, "degrees": v, "gamma": v, "radius": v, "amount": v, "strength": v }));
                    }
                }
            }
            if let Some(f) = str_field(input, &["filter", "preset"]) {
                ops.push(json!({ "op": "filter", "filter": f }));
            }
        }
        let op_count = ops.len();
        for op in &ops {
            cur = adjust_photo_op(cur, op);
        }
        let artifact = art_with_options(&cur, "edited", &format, quality, bg, lossless, false)?;
        return Ok(ToolOutput {
            result: json!({
                "width": cur.width(),
                "height": cur.height(),
                "operations": op_count,
            }),
            artifacts: vec![artifact],
            warnings: vec![],
        });
    }

    if slug == "colorblindness-simulator" {
        let palette: Vec<String> = input
            .get("palette")
            .or_else(|| input.get("colors"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let sev_override = input.get("severity").and_then(Value::as_f64);
        let threshold = f64_or(input, "threshold", 15.0).clamp(1.0, 100.0);
        let palette_analysis = if !palette.is_empty() {
            Some(analyze_cvd_palette(&palette, sev_override, threshold))
        } else {
            None
        };

        if !has_file_input(input) && palette_analysis.is_some() {
            let card = render_palette_cvd_card(&palette, sev_override);
            let artifact =
                art_with_options(&card, "cvd-palette", &format, quality, bg, lossless, false)?;
            return Ok(ToolOutput {
                result: json!({
                    "op": "colorblind",
                    "width": card.width(),
                    "height": card.height(),
                    "types": ALL_CVD_TYPES,
                    "palette_analysis": palette_analysis,
                }),
                artifacts: vec![artifact],
                warnings: vec![],
            });
        }

        let img = load(input, opts)?;
        let mode = str_field(input, &["mode"]).unwrap_or("single");
        let want_grid =
            mode == "grid" || mode == "all" || mode == "sheet" || bool_or(input, "grid", false);
        let out = if want_grid {
            // 3x3 grid: Original + 8 CVD types
            let cell_w = img.width().clamp(64, 480);
            let cell_h = ((f64::from(img.height()) * f64::from(cell_w)
                / f64::from(img.width().max(1)))
            .round() as u32)
                .clamp(48, 480);
            let thumb = img.resize_exact(cell_w, cell_h, FilterType::Lanczos3);
            let label_h = 28u32;
            let gap = 12u32;
            let gw = 3 * cell_w + 4 * gap;
            let gh = 3 * (cell_h + label_h) + 4 * gap;
            let mut sheet = RgbaImage::from_pixel(gw, gh, Rgba([248, 250, 252, 255]));
            let labels = [
                "original",
                "protanopia",
                "protanomaly",
                "deuteranopia",
                "deuteranomaly",
                "tritanopia",
                "tritanomaly",
                "achromatopsia",
                "achromatomaly",
            ];
            for (idx, lbl) in labels.iter().enumerate() {
                let r = idx as u32 / 3;
                let c = idx as u32 % 3;
                let px = gap + c * (cell_w + gap);
                let py = gap + r * (cell_h + label_h + gap);
                let panel = if idx == 0 {
                    thumb.clone()
                } else {
                    let def = if lbl.ends_with("omaly") { 0.6 } else { 1.0 };
                    let (_, m) = machado_matrix(lbl, sev_override.unwrap_or(def));
                    apply_pixel(&thumb, |rr, gg, bb| simulate_cvd_rgb(rr, gg, bb, &m))
                };
                overlay_alpha(&mut sheet, &panel.to_rgba8(), px as i32, py as i32);
                if let Some(font) = NOTO_FONT.as_ref() {
                    draw_text_alpha(
                        &mut sheet,
                        font,
                        Rgba([15, 23, 42, 255]),
                        (px + 4) as f32,
                        (py + cell_h + 6) as f32,
                        14.0,
                        lbl,
                    );
                }
            }
            DynamicImage::ImageRgba8(sheet)
        } else {
            filter(&img, "colorblind", input)
        };
        let artifact = art_with_options(&out, "filtered", &format, quality, bg, lossless, false)?;
        let mut res = json!({
            "op": "colorblind",
            "type": str_field(input, &["kind", "type"]).unwrap_or("deuteranopia"),
            "types": ALL_CVD_TYPES,
            "width": out.width(),
            "height": out.height(),
        });
        if let Some(pa) = palette_analysis {
            res["palette_analysis"] = pa;
        }
        return Ok(ToolOutput {
            result: res,
            artifacts: vec![artifact],
            warnings: vec![],
        });
    }

    let op = match slug {
        "grayscale-image" => "grayscale",
        "sepia-image" => "sepia",
        "invert-image-colors" => "invert",
        "blur-image" => "blur",
        "sharpen-image" => "sharpen",
        "emboss-image" => "emboss",
        "edge-detect-image" => "edges",
        "posterize-image" => "posterize",
        "solarize-image" => "solarize",
        "threshold-image" => "threshold",
        "duotone-image" => "duotone",
        "hue-rotate-image" => "hue",
        "gamma-adjust-image" => "gamma",
        "vignette-image" => "vignette",
        "film-grain-image" => "grain",
        "pixelate-image" => "pixelate",
        "halftone-image" => "halftone",
        "pencil-sketch-image" => "sketch",
        "tint-image" => "colorize",
        "simulate-image-colorblindness" => "colorblind",
        "image-filters" => str_field(
            input,
            &["preset", "filter", "effect", "op", "mode", "initial"],
        )
        .unwrap_or("vintage"),
        _ => str_field(
            input,
            &["effect", "filter", "preset", "op", "mode", "initial"],
        )
        .unwrap_or("grayscale"),
    };

    if let Some(files) = input
        .get("files")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty() && !has_file_input(input))
    {
        let mut artifacts = Vec::new();
        let mut warnings = Vec::new();
        for (i, f) in files.iter().enumerate() {
            let raw = bytes(f, opts)?;
            let im = match load_from_bytes(&raw) {
                Ok(im) => im,
                Err(e) => {
                    warnings.push(format!("image {i}: {}", e.message));
                    continue;
                }
            };
            let out = filter(&im, op, input);
            let stem = f
                .get("name")
                .and_then(Value::as_str)
                .and_then(|s| s.rsplit_once('.').map(|(a, _)| a).or(Some(s)))
                .unwrap_or("filtered");
            let fname = if stem == "filtered" {
                format!("filtered-{i}")
            } else {
                stem.to_owned()
            };
            artifacts.push(art_with_options(
                &out, &fname, &format, quality, bg, lossless, false,
            )?);
        }
        if artifacts.is_empty() {
            return Err(ToolError::field("files", "could not process any image"));
        }
        let count = artifacts.len();
        if count > 1 || bool_or(input, "zip", false) {
            let entries: Vec<(String, Vec<u8>)> = artifacts
                .iter()
                .map(|a| (a.filename.clone(), a.bytes.clone()))
                .collect();
            artifacts.push(make_zip_artifact("filtered.zip", &entries)?);
        }
        return Ok(ToolOutput {
            result: json!({"op": op, "count": count}),
            artifacts,
            warnings,
        });
    }

    let img = load(input, opts)?;
    let mut out = filter(&img, op, input);
    if slug == "image-filters" {
        for key in ["brightness", "contrast", "saturation"] {
            if let Some(val) = input.get(key).filter(|v| v.is_number()) {
                out = adjust_photo_op(out, &json!({ "op": key, "value": val }));
            }
        }
    }
    let artifact = art_with_options(&out, "filtered", &format, quality, bg, lossless, false)?;
    Ok(ToolOutput {
        result: json!({"op": op, "width": out.width(), "height": out.height()}),
        artifacts: vec![artifact],
        warnings: vec![],
    })
}
