//! CSV charts (SVG + PNG via resvg), descriptive stats/percentiles/SD, and realistic VN/EN mock data.

use crate::common::*;
use omni_utility_core::{Artifact, Result, ToolError, ToolOutput};
use rand::Rng as _;
use rand_chacha::ChaCha8Rng;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// Charts (`csv-chart-generator`) -> SVG (`artifacts[0]`) + PNG (`artifacts[1]`)
// ---------------------------------------------------------------------------

const CHART_PALETTE: &[&str] = &[
    "#0f766e", "#2563eb", "#d97706", "#dc2626", "#7c3aed", "#059669", "#db2777", "#0891b2",
];

fn svg_to_png(svg: &str, w: u32, h: u32) -> Option<Vec<u8>> {
    let opt = usvg_options();
    let tree = resvg::usvg::Tree::from_str(svg, &opt).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    let sz = tree.size();
    let sx = w as f32 / sz.width().max(1.0);
    let sy = h as f32 / sz.height().max(1.0);
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().ok()
}

fn agg_values(vals: &[f64], agg: &str) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    match agg {
        "avg" | "mean" => vals.iter().sum::<f64>() / vals.len() as f64,
        "count" => vals.len() as f64,
        "min" => vals.iter().copied().fold(f64::INFINITY, f64::min),
        "max" => vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        _ => vals.iter().sum::<f64>(),
    }
}

pub(super) fn csv_chart(input: &Value) -> Result<ToolOutput> {
    let (h, r) = super::csv_tools::parse_csv(input)?;
    let chart_type = str_field(input, &["type", "chart", "chart_type"])
        .unwrap_or("horizontal_bar")
        .to_ascii_lowercase();
    let title = str_field(input, &["title"]).unwrap_or("");
    let agg = str_field(input, &["aggregate", "agg"])
        .unwrap_or("")
        .to_ascii_lowercase();
    let label_col = str_field(input, &["label", "x"])
        .unwrap_or_else(|| h.first().map_or("", String::as_str))
        .to_owned();
    let li = h.iter().position(|x| x == &label_col).unwrap_or(0);

    let mut series_cols: Vec<String> = input
        .get("series")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if series_cols.is_empty() {
        let v_col = str_field(input, &["value", "y"])
            .unwrap_or_else(|| h.get(1).map_or("", String::as_str))
            .to_owned();
        if !v_col.is_empty() {
            series_cols.push(v_col);
        }
    }
    let series_idx: Vec<(String, usize)> = series_cols
        .iter()
        .map(|name| {
            let idx = h.iter().position(|x| x == name).unwrap_or(1);
            (name.clone(), idx)
        })
        .collect();

    let parse_f = |row: &[String], idx: usize| -> Option<f64> {
        row.get(idx)?
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    };

    let limit = u64_or(input, "limit", 40).clamp(1, 200) as usize;
    let w = (u64_or(input, "width", 720) as f64).clamp(320.0, 2000.0);

    // Collect rows (with optional grouping by label when `aggregate` is set)
    let mut labels: Vec<String> = Vec::new();
    let mut series_data: Vec<Vec<f64>> = vec![Vec::new(); series_idx.len().max(1)];
    if !agg.is_empty() && !matches!(chart_type.as_str(), "scatter") {
        let mut grouped: BTreeMap<String, Vec<Vec<f64>>> = BTreeMap::new();
        for row in &r {
            let lbl = row.get(li).cloned().unwrap_or_default();
            let entry = grouped
                .entry(lbl)
                .or_insert_with(|| vec![Vec::new(); series_idx.len().max(1)]);
            for (si, (_, ci)) in series_idx.iter().enumerate() {
                if let Some(v) = parse_f(row, *ci) {
                    entry[si].push(v);
                }
            }
        }
        for (lbl, cols_vals) in grouped.into_iter().take(limit) {
            labels.push(lbl);
            for (si, vals) in cols_vals.iter().enumerate() {
                series_data[si].push(agg_values(vals, &agg));
            }
        }
    } else {
        for row in r.iter().take(limit) {
            let lbl = row.get(li).cloned().unwrap_or_default();
            let mut row_vals = Vec::new();
            let mut ok = true;
            for (_, ci) in &series_idx {
                if let Some(v) = parse_f(row, *ci) {
                    row_vals.push(v);
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && !row_vals.is_empty() {
                labels.push(lbl);
                for (si, v) in row_vals.into_iter().enumerate() {
                    series_data[si].push(v);
                }
            }
        }
    }

    let primary = series_data.first().cloned().unwrap_or_default();
    let max_val = series_data
        .iter()
        .flatten()
        .copied()
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let min_val = series_data
        .iter()
        .flatten()
        .copied()
        .fold(0.0_f64, f64::min)
        .min(0.0);
    let span = (max_val - min_val).max(1.0);

    let title_offset = if title.is_empty() { 0.0 } else { 32.0 };
    let (svg, h_px): (String, f64) = match chart_type.as_str() {
        "pie" | "donut" => {
            let height = 420.0 + title_offset;
            let cx = 220.0;
            let cy = title_offset + 205.0;
            let r_outer = 145.0;
            let r_inner = if chart_type == "donut" { 75.0 } else { 0.0 };
            let total: f64 = primary.iter().map(|v| v.max(0.0)).sum::<f64>().max(1e-9);
            let mut s = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{height}" viewBox="0 0 {w} {height}"><rect width="100%" height="100%" fill="#ffffff"/>"##
            );
            if !title.is_empty() {
                s.push_str(&format!(
                    r##"<text x="24" y="28" font-size="18" font-weight="bold" fill="#0f172a">{}</text>"##,
                    html_escape(title)
                ));
            }
            let mut angle = -std::f64::consts::FRAC_PI_2;
            for (i, (lbl, &val)) in labels.iter().zip(primary.iter()).enumerate() {
                let v = val.max(0.0);
                let sweep = (v / total) * std::f64::consts::TAU;
                let end = angle + sweep;
                let x1 = cx + r_outer * angle.cos();
                let y1 = cy + r_outer * angle.sin();
                let x2 = cx + r_outer * end.cos();
                let y2 = cy + r_outer * end.sin();
                let large = if sweep > std::f64::consts::PI { 1 } else { 0 };
                let color = CHART_PALETTE[i % CHART_PALETTE.len()];
                if r_inner > 0.0 {
                    let ix1 = cx + r_inner * end.cos();
                    let iy1 = cy + r_inner * end.sin();
                    let ix2 = cx + r_inner * angle.cos();
                    let iy2 = cy + r_inner * angle.sin();
                    s.push_str(&format!(
                        r##"<path d="M {x1:.2} {y1:.2} A {r_outer} {r_outer} 0 {large} 1 {x2:.2} {y2:.2} L {ix1:.2} {iy1:.2} A {r_inner} {r_inner} 0 {large} 0 {ix2:.2} {iy2:.2} Z" fill="{color}" stroke="#ffffff" stroke-width="2"/>"##
                    ));
                } else {
                    s.push_str(&format!(
                        r##"<path d="M {cx} {cy} L {x1:.2} {y1:.2} A {r_outer} {r_outer} 0 {large} 1 {x2:.2} {y2:.2} Z" fill="{color}" stroke="#ffffff" stroke-width="2"/>"##
                    ));
                }
                let ly = title_offset + 52.0 + (i as f64) * 24.0;
                if ly < height - 16.0 {
                    let pct = v / total * 100.0;
                    s.push_str(&format!(
                        r##"<rect x="410" y="{:.1}" width="14" height="14" rx="2" fill="{color}"/><text x="432" y="{:.1}" font-size="13" fill="#1e293b">{}: {} ({:.1}%)</text>"##,
                        ly - 11.0,
                        ly,
                        html_escape(lbl),
                        v,
                        pct
                    ));
                }
                angle = end;
            }
            s.push_str("</svg>");
            (s, height)
        }
        "line" | "multi_line" | "area" => {
            let height = 400.0 + title_offset;
            let pad_l = 64.0;
            let pad_r = 28.0;
            let pad_t = title_offset + 34.0;
            let pad_b = 56.0;
            let plot_w = (w - pad_l - pad_r).max(60.0);
            let plot_h = (height - pad_t - pad_b).max(60.0);
            let mut s = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{height}" viewBox="0 0 {w} {height}"><rect width="100%" height="100%" fill="#ffffff"/>"##
            );
            if !title.is_empty() {
                s.push_str(&format!(
                    r##"<text x="{pad_l}" y="26" font-size="17" font-weight="bold" fill="#0f172a">{}</text>"##,
                    html_escape(title)
                ));
            }
            for step in 0..=4 {
                let frac = step as f64 / 4.0;
                let gy = pad_t + plot_h * (1.0 - frac);
                let gval = min_val + span * frac;
                s.push_str(&format!(
                    r##"<line x1="{pad_l}" y1="{gy:.1}" x2="{:.1}" y2="{gy:.1}" stroke="#e2e8f0" stroke-width="1"/><text x="{:.1}" y="{:.1}" text-anchor="end" font-size="11" fill="#64748b">{gval:.1}</text>"##,
                    pad_l + plot_w,
                    pad_l - 8.0,
                    gy + 4.0
                ));
            }
            let n_pts = labels.len().max(1);
            for (si, vals) in series_data.iter().enumerate() {
                let color = CHART_PALETTE[si % CHART_PALETTE.len()];
                let mut pts_str = Vec::new();
                for (i, &val) in vals.iter().enumerate() {
                    let x = if n_pts <= 1 {
                        pad_l + plot_w / 2.0
                    } else {
                        pad_l + (i as f64 / (n_pts - 1) as f64) * plot_w
                    };
                    let y = pad_t + plot_h * (1.0 - (val - min_val) / span);
                    pts_str.push(format!("{x:.1},{y:.1}"));
                }
                if !pts_str.is_empty() {
                    s.push_str(&format!(
                        r##"<polyline fill="none" stroke="{color}" stroke-width="2.5" points="{}"/>"##,
                        pts_str.join(" ")
                    ));
                    for (i, &val) in vals.iter().enumerate() {
                        let x = if n_pts <= 1 {
                            pad_l + plot_w / 2.0
                        } else {
                            pad_l + (i as f64 / (n_pts - 1) as f64) * plot_w
                        };
                        let y = pad_t + plot_h * (1.0 - (val - min_val) / span);
                        s.push_str(&format!(
                            r##"<circle cx="{x:.1}" cy="{y:.1}" r="3.5" fill="{color}"/>"##
                        ));
                    }
                }
            }
            let stride = (labels.len() / 8).max(1);
            for (i, lbl) in labels.iter().enumerate().step_by(stride) {
                let x = if n_pts <= 1 {
                    pad_l + plot_w / 2.0
                } else {
                    pad_l + (i as f64 / (n_pts - 1) as f64) * plot_w
                };
                s.push_str(&format!(
                    r##"<text x="{x:.1}" y="{:.1}" text-anchor="middle" font-size="11" fill="#334155">{}</text>"##,
                    pad_t + plot_h + 20.0,
                    html_escape(lbl)
                ));
            }
            s.push_str("</svg>");
            (s, height)
        }
        "scatter" => {
            let height = 400.0 + title_offset;
            let pad_l = 64.0;
            let pad_r = 28.0;
            let pad_t = title_offset + 34.0;
            let pad_b = 50.0;
            let plot_w = (w - pad_l - pad_r).max(60.0);
            let plot_h = (height - pad_t - pad_b).max(60.0);
            let mut xy_pts = Vec::new();
            for row in r.iter().take(limit) {
                if let (Some(xv), Some(yv)) = (
                    parse_f(row, li),
                    parse_f(row, series_idx.first().map_or(1, |x| x.1)),
                ) {
                    xy_pts.push((xv, yv));
                }
            }
            let x_min = xy_pts
                .iter()
                .map(|p| p.0)
                .fold(f64::INFINITY, f64::min)
                .min(0.0);
            let x_max = xy_pts
                .iter()
                .map(|p| p.0)
                .fold(f64::NEG_INFINITY, f64::max)
                .max(x_min + 1.0);
            let y_min = xy_pts
                .iter()
                .map(|p| p.1)
                .fold(f64::INFINITY, f64::min)
                .min(0.0);
            let y_max = xy_pts
                .iter()
                .map(|p| p.1)
                .fold(f64::NEG_INFINITY, f64::max)
                .max(y_min + 1.0);
            let x_span = (x_max - x_min).max(1.0);
            let y_span = (y_max - y_min).max(1.0);
            let mut s = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{height}" viewBox="0 0 {w} {height}"><rect width="100%" height="100%" fill="#ffffff"/><rect x="{pad_l}" y="{pad_t}" width="{plot_w}" height="{plot_h}" fill="none" stroke="#cbd5e1"/>"##
            );
            for (xv, yv) in &xy_pts {
                let x = pad_l + ((*xv - x_min) / x_span) * plot_w;
                let y = pad_t + plot_h * (1.0 - (*yv - y_min) / y_span);
                s.push_str(&format!(r##"<circle cx="{x:.1}" cy="{y:.1}" r="4.5" fill="#0f766e" fill-opacity="0.75"/>"##));
            }
            s.push_str("</svg>");
            (s, height)
        }
        "bar" | "grouped_bar" | "stacked_bar" => {
            let height = 400.0 + title_offset;
            let pad_l = 64.0;
            let pad_r = 28.0;
            let pad_t = title_offset + 34.0;
            let pad_b = 58.0;
            let plot_w = (w - pad_l - pad_r).max(60.0);
            let plot_h = (height - pad_t - pad_b).max(60.0);
            let is_stacked = chart_type == "stacked_bar";
            let eff_max = if is_stacked {
                (0..labels.len())
                    .map(|i| {
                        series_data
                            .iter()
                            .map(|s| s.get(i).copied().unwrap_or(0.0).max(0.0))
                            .sum::<f64>()
                    })
                    .fold(1.0_f64, f64::max)
            } else {
                max_val
            };
            let eff_span = (eff_max - min_val).max(1.0);
            let zero_y = pad_t + plot_h * (1.0 - (0.0 - min_val) / eff_span);
            let mut s = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{height}" viewBox="0 0 {w} {height}"><rect width="100%" height="100%" fill="#ffffff"/>"##
            );
            if !title.is_empty() {
                s.push_str(&format!(
                    r##"<text x="{pad_l}" y="26" font-size="17" font-weight="bold" fill="#0f172a">{}</text>"##,
                    html_escape(title)
                ));
            }
            s.push_str(&format!(
                r##"<line x1="{pad_l}" y1="{zero_y:.1}" x2="{:.1}" y2="{zero_y:.1}" stroke="#94a3b8" stroke-width="1"/>"##,
                pad_l + plot_w
            ));
            let n_groups = labels.len().max(1);
            let group_w = plot_w / n_groups as f64;
            let n_series = series_data.len().max(1);
            for (gi, lbl) in labels.iter().enumerate() {
                if is_stacked {
                    let bw = (group_w * 0.65).max(4.0);
                    let x = pad_l + gi as f64 * group_w + (group_w - bw) / 2.0;
                    let mut cur_y = zero_y;
                    for (si, vals) in series_data.iter().enumerate() {
                        let v = vals.get(gi).copied().unwrap_or(0.0).max(0.0);
                        let bh = ((v / eff_span) * plot_h).max(0.0);
                        cur_y -= bh;
                        let color = CHART_PALETTE[si % CHART_PALETTE.len()];
                        s.push_str(&format!(
                            r##"<rect x="{x:.1}" y="{cur_y:.1}" width="{bw:.1}" height="{bh:.1}" fill="{color}"/>"##
                        ));
                    }
                } else {
                    let inner_w = (group_w * 0.78).max(4.0);
                    let bw = (inner_w / n_series as f64).max(3.0);
                    let gx = pad_l + gi as f64 * group_w + (group_w - inner_w) / 2.0;
                    for (si, vals) in series_data.iter().enumerate() {
                        let v = vals.get(gi).copied().unwrap_or(0.0);
                        let bh = ((v.abs() / eff_span) * plot_h).max(0.0);
                        let y = if v >= 0.0 { zero_y - bh } else { zero_y };
                        let x = gx + si as f64 * bw;
                        let color = CHART_PALETTE[si % CHART_PALETTE.len()];
                        s.push_str(&format!(
                            r##"<rect x="{x:.1}" y="{y:.1}" width="{bw:.1}" height="{bh:.1}" fill="{color}"/>"##
                        ));
                    }
                }
                let cx = pad_l + gi as f64 * group_w + group_w / 2.0;
                s.push_str(&format!(
                    r##"<text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="11" fill="#334155">{}</text>"##,
                    pad_t + plot_h + 18.0,
                    html_escape(lbl)
                ));
            }
            s.push_str("</svg>");
            (s, height)
        }
        _ => {
            // Default horizontal bar (keeps `width="-` impossible even for negative values!)
            let bh = 28.0;
            let height = (labels.len() as f64 * bh + 48.0 + title_offset).clamp(80.0, 2000.0);
            let mut s = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{height}" viewBox="0 0 {w} {height}"><rect width="100%" height="100%" fill="#ffffff"/>"##
            );
            if !title.is_empty() {
                s.push_str(&format!(
                    r##"<text x="14" y="24" font-size="16" font-weight="bold" fill="#0f172a">{}</text>"##,
                    html_escape(title)
                ));
            }
            let bar_area = (w - 280.0).max(80.0);
            for (i, (label, &val)) in labels.iter().zip(primary.iter()).enumerate() {
                let y = title_offset + 20.0 + i as f64 * bh;
                let bw = ((val.max(0.0) / max_val) * bar_area).max(0.0);
                s.push_str(&format!(
                    r##"<text x="12" y="{:.1}" font-size="13" fill="#0f172a">{}</text><rect x="220" y="{:.1}" width="{:.1}" height="18" rx="3" fill="#0f766e"/><text x="{:.1}" y="{:.1}" font-size="12" fill="#334155">{}</text>"##,
                    y + 14.0,
                    html_escape(label),
                    y,
                    bw,
                    226.0 + bw,
                    y + 14.0,
                    val
                ));
            }
            s.push_str("</svg>");
            (s, height)
        }
    };

    let mut artifacts = vec![Artifact::new(
        "chart.svg",
        "image/svg+xml",
        svg.clone().into_bytes(),
    )];
    if let Some(png) = svg_to_png(&svg, w as u32, h_px as u32) {
        artifacts.push(Artifact::new("chart.png", "image/png", png));
    }

    Ok(ToolOutput {
        result: json!({
            "type": chart_type,
            "labels": labels.len(),
            "series": series_idx.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            "min": min_val,
            "max": max_val
        }),
        artifacts,
        warnings: vec![],
    })
}

// ---------------------------------------------------------------------------
// Descriptive Statistics, Custom Percentiles & Rank, Z-scores & Breakdown
// ---------------------------------------------------------------------------

fn parse_numbers(input: &Value) -> Vec<f64> {
    for k in ["numbers", "values", "data"] {
        if let Some(arr) = input.get(k).and_then(Value::as_array) {
            let nums: Vec<f64> = arr
                .iter()
                .filter_map(|v| {
                    v.as_f64()
                        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
                })
                .filter(|v| v.is_finite())
                .collect();
            if !nums.is_empty() {
                return nums;
            }
        }
    }
    let raw = str_field(input, &["numbers", "values", "data", "text"]).unwrap_or("");
    let comma_decimal = (raw.contains(';') || raw.contains('\n')) && !raw.contains(", ");
    raw.split(|c: char| c.is_whitespace() || c == ';' || (!comma_decimal && c == ','))
        .filter_map(|s| {
            let cleaned = if comma_decimal {
                s.trim().replace(',', ".")
            } else {
                s.trim().to_owned()
            };
            cleaned.parse::<f64>().ok()
        })
        .filter(|v| v.is_finite())
        .collect()
}

fn percentile_inc(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = (sorted.len() - 1) as f64 * p / 100.0;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo as f64)
    }
}

fn percentile_exc(sorted: &[f64], p: f64) -> Option<f64> {
    let n = sorted.len();
    if n < 2 {
        return None;
    }
    let rank = (p / 100.0) * (n as f64 + 1.0);
    if rank < 1.0 || rank > n as f64 {
        return None;
    }
    let idx = rank.floor() as usize;
    let frac = rank - rank.floor();
    if idx >= n {
        Some(sorted[n - 1])
    } else {
        Some(sorted[idx - 1] + frac * (sorted[idx] - sorted[idx - 1]))
    }
}

pub(super) fn stats_tool(slug: &str, input: &Value) -> Result<Value> {
    let orig_nums = parse_numbers(input);
    if orig_nums.is_empty() {
        return Err(ToolError::field(
            "numbers",
            "at least one number is required",
        ));
    }
    let mut nums = orig_nums.clone();
    nums.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = nums.len() as f64;
    let sum: f64 = nums.iter().sum();
    let mean = sum / n;
    let var_pop = nums.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
    let var_sample = if nums.len() > 1 {
        nums.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)
    } else {
        0.0
    };
    let sd_sample = var_sample.sqrt();
    let sd_pop = var_pop.sqrt();
    let median = percentile_inc(&nums, 50.0);
    let q1 = percentile_inc(&nums, 25.0);
    let q3 = percentile_inc(&nums, 75.0);
    let p90 = percentile_inc(&nums, 90.0);
    let p95 = percentile_inc(&nums, 95.0);

    let sample_skew = if nums.len() > 2 && sd_sample > 0.0 {
        n / ((n - 1.0) * (n - 2.0))
            * nums
                .iter()
                .map(|x| ((x - mean) / sd_sample).powi(3))
                .sum::<f64>()
    } else {
        0.0
    };
    let kurt = if nums.len() > 3 && sd_sample > 0.0 {
        n * (n + 1.0) / ((n - 1.0) * (n - 2.0) * (n - 3.0))
            * nums
                .iter()
                .map(|x| ((x - mean) / sd_sample).powi(4))
                .sum::<f64>()
            - 3.0 * (n - 1.0).powi(2) / ((n - 2.0) * (n - 3.0))
    } else {
        0.0
    };
    let cv = if mean == 0.0 {
        0.0
    } else {
        sd_sample / mean * 100.0
    };
    let sem = sd_sample / n.sqrt();
    let geometric = if nums.iter().all(|x| *x > 0.0) {
        Some((nums.iter().map(|x| x.ln()).sum::<f64>() / n).exp())
    } else {
        None
    };
    let harmonic = if nums.iter().all(|x| x.abs() > 0.0) {
        Some(n / nums.iter().map(|x| 1.0 / x).sum::<f64>())
    } else {
        None
    };

    let mut base = json!({
        "count": nums.len(),
        "sum": sum,
        "mean": mean,
        "median": median,
        "min": nums[0],
        "max": nums[nums.len() - 1],
        "range": nums[nums.len() - 1] - nums[0],
        "variance_population": var_pop,
        "variance_sample": var_sample,
        "sd_population": sd_pop,
        "sd_sample": sd_sample,
        "q1": q1,
        "q3": q3,
        "iqr": q3 - q1,
        "p25": q1,
        "p50": median,
        "p75": q3,
        "p90": p90,
        "p95": p95,
        "skewness": sample_skew,
        "kurtosis": kurt,
        "cv": cv,
        "sem": sem,
        "geometric_mean": geometric,
        "harmonic_mean": harmonic
    });

    if slug == "descriptive-statistics" {
        let mut freq: BTreeMap<String, (f64, usize)> = BTreeMap::new();
        for &v in &nums {
            let key = format!("{v}");
            freq.entry(key).and_modify(|e| e.1 += 1).or_insert((v, 1));
        }
        let max_freq = freq.values().map(|(_, c)| *c).max().unwrap_or(0);
        let modes: Vec<f64> = if max_freq > 1 {
            freq.values()
                .filter_map(|(v, c)| if *c == max_freq { Some(*v) } else { None })
                .collect()
        } else {
            Vec::new()
        };
        let min_v = nums[0];
        let max_v = nums[nums.len() - 1];
        let bin_count = (n.log2().ceil() as usize + 1).clamp(1, 20);
        let bin_w = ((max_v - min_v) / bin_count as f64).max(1e-9);
        let mut bins = vec![0usize; bin_count];
        for &v in &nums {
            let mut bi = ((v - min_v) / bin_w).floor() as usize;
            if bi >= bin_count {
                bi = bin_count - 1;
            }
            bins[bi] += 1;
        }
        let histogram: Vec<Value> = bins
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                let lo = min_v + i as f64 * bin_w;
                let hi = lo + bin_w;
                json!({"from": lo, "to": hi, "count": c})
            })
            .collect();
        base["mode"] = json!(modes);
        base["mode_frequency"] = json!(max_freq);
        base["histogram"] = json!(histogram);
    } else if slug == "percentile-calculator" {
        let p = f64_or(input, "p", 50.0).clamp(0.0, 100.0);
        let method = str_field(input, &["method"])
            .unwrap_or("inclusive")
            .to_ascii_lowercase();
        let custom_val = match method.as_str() {
            "exclusive" | "exc" => percentile_exc(&nums, p),
            "nearest" => {
                let idx = ((p / 100.0) * nums.len() as f64).ceil().max(1.0) as usize - 1;
                Some(nums[idx.min(nums.len() - 1)])
            }
            _ => Some(percentile_inc(&nums, p)),
        };
        base["p"] = json!(p);
        base["method"] = json!(method);
        base["custom_percentile"] = json!(custom_val);
        base["percentile_exc"] = json!(percentile_exc(&nums, p));
        if let Some(target_v) = input.get("value").and_then(Value::as_f64) {
            let le_count = nums.iter().filter(|&&x| x <= target_v).count();
            base["percentile_rank"] = json!(le_count as f64 / n * 100.0);
            base["value"] = json!(target_v);
        }
    } else if slug == "standard-deviation-calculator" {
        let z_scores: Vec<Value> = orig_nums
            .iter()
            .map(|&x| {
                let dev = x - mean;
                let z = if sd_sample > 0.0 { dev / sd_sample } else { 0.0 };
                json!({"value": x, "deviation": dev, "squared_deviation": dev.powi(2), "z_score": z})
            })
            .collect();
        let sq_sum: f64 = orig_nums.iter().map(|&x| (x - mean).powi(2)).sum();
        base["z_scores"] = json!(z_scores);
        base["steps"] = json!([
            format!("Step 1: Compute mean μ = {sum} / {} = {mean:.4}", nums.len()),
            format!("Step 2: Sum of squared deviations Σ(xᵢ - μ)² = {sq_sum:.4}"),
            format!("Step 3: Sample variance s² = {sq_sum:.4} / {} = {var_sample:.4} (population σ² = {var_pop:.4})", nums.len().saturating_sub(1).max(1)),
            format!("Step 4: Sample std dev s = √{var_sample:.4} = {sd_sample:.4} (population σ = {sd_pop:.4})")
        ]);
    }

    Ok(base)
}

// ---------------------------------------------------------------------------
// Realistic VN + Global Mock Data Generator (42+ field types, up to 50,000 rows)
// ---------------------------------------------------------------------------

const VN_LAST: &[&str] = &[
    "Nguyễn", "Trần", "Lê", "Phạm", "Hoàng", "Huỳnh", "Phan", "Vũ", "Võ", "Đặng", "Bùi", "Đỗ",
    "Hồ", "Ngô", "Dương", "Lý", "Trương", "Đinh", "Đoàn", "Mai",
];
const VN_MID: &[&str] = &[
    "Văn", "Thị", "Minh", "Ngọc", "Hoàng", "Gia", "Đức", "Thanh", "Quốc", "Anh",
];
const VN_FIRST: &[&str] = &[
    "An", "Bình", "Chi", "Dũng", "Hà", "Hùng", "Lan", "Minh", "Nga", "Phúc", "Tuấn", "Trang",
    "Huy", "Thảo", "Khánh", "Linh", "Nam", "Phương", "Quân", "Vy", "Khoa", "Nhi", "Tâm", "Sơn",
];
const EN_FIRST: &[&str] = &[
    "Alice", "Bob", "Charlie", "Diana", "Ethan", "Fiona", "George", "Hannah", "Ivan", "Julia",
    "Kevin", "Laura", "Michael", "Nina", "Oscar", "Paula",
];
const EN_LAST: &[&str] = &[
    "Smith", "Johnson", "Williams", "Brown", "Jones", "Garcia", "Miller", "Davis", "Wilson",
    "Taylor", "Anderson", "Thomas", "Moore", "Martin", "Lee", "Clark",
];
const VN_CITIES: &[&str] = &[
    "Hà Nội",
    "TP. Hồ Chí Minh",
    "Đà Nẵng",
    "Hải Phòng",
    "Cần Thơ",
    "Huế",
    "Nha Trang",
    "Biên Hòa",
    "Vũng Tàu",
    "Đà Lạt",
    "Bình Dương",
    "Bắc Ninh",
    "Quảng Ninh",
    "Thanh Hóa",
];
const VN_DISTRICTS: &[&str] = &[
    "Quận 1",
    "Quận 3",
    "Quận 7",
    "Bình Thạnh",
    "Cầu Giấy",
    "Đống Đa",
    "Ba Đình",
    "Hoàn Kiếm",
    "Hải Châu",
    "Sơn Trà",
    "Ninh Kiều",
    "Lê Chân",
];
const VN_WARDS: &[&str] = &[
    "Phường Bến Nghé",
    "Phường Thảo Điền",
    "Phường Dịch Vọng",
    "Phường Láng Hạ",
    "Phường Thạch Thang",
    "Phường Xuân Thủy",
    "Phường Tân Phú",
    "Phường Trung Hòa",
];
const VN_STREETS: &[&str] = &[
    "Lê Lợi",
    "Nguyễn Huệ",
    "Trần Hưng Đạo",
    "Hai Bà Trưng",
    "Cầu Giấy",
    "Xuân Thủy",
    "Nguyễn Thị Minh Khai",
    "Điện Biên Phủ",
    "Võ Văn Kiệt",
    "Hoàng Diệu",
    "Phan Châu Trinh",
];
const VN_BANKS: &[&str] = &[
    "Vietcombank",
    "Techcombank",
    "MB Bank",
    "BIDV",
    "VietinBank",
    "ACB",
    "VPBank",
    "TPBank",
    "Sacombank",
    "HDBank",
    "VIB",
    "MSB",
];
const COMPANIES: &[&str] = &[
    "Infinite Agent Labs",
    "Công ty CP Giải pháp Số Việt",
    "Tập đoàn Minh Long",
    "Công ty TNHH Thương mại Sao Mai",
    "Công ty CP Hạ tầng Đám mây",
    "Studio Sáng tạo Á Đông",
];
const JOBS: &[&str] = &[
    "Kỹ sư phần mềm",
    "Quản lý sản phẩm",
    "Chuyên viên phân tích dữ liệu",
    "Thiết kế UI/UX",
    "Kỹ sư DevOps",
    "Chuyên viên bảo mật",
    "Kế toán trưởng",
    "Nhân viên kinh doanh",
];
const PRODUCTS: &[&str] = &[
    "Bàn phím cơ không dây",
    "Chuột công thái học",
    "Màn hình 4K USB-C",
    "Tai nghe chống ồn",
    "Giá đỡ laptop nhôm",
    "Ổ cứng SSD NVMe 1TB",
    "Micro thu âm USB",
    "Cáp sạc nhanh 100W",
];
const LOREM_WORDS: &[&str] = &[
    "lorem",
    "ipsum",
    "dolor",
    "sit",
    "amet",
    "consectetur",
    "adipiscing",
    "elit",
    "sed",
    "do",
    "eiusmod",
    "tempor",
    "incididunt",
    "ut",
    "labore",
    "et",
    "dolore",
    "magna",
    "aliqua",
];

fn mock_field_val(kind: &str, i: usize, rng: &mut ChaCha8Rng) -> Value {
    let k = kind.trim().to_ascii_lowercase();
    match k.as_str() {
        "id" => json!(i + 1),
        "uuid" => {
            let b: [u8; 16] = rng.random();
            let u = uuid::Builder::from_random_bytes(b).into_uuid();
            json!(u.to_string())
        }
        "name" | "full_name" | "ho_ten" => {
            let l = VN_LAST[rng.random_range(0..VN_LAST.len())];
            let m = VN_MID[rng.random_range(0..VN_MID.len())];
            let f = VN_FIRST[rng.random_range(0..VN_FIRST.len())];
            json!(format!("{l} {m} {f}"))
        }
        "first_name" => json!(VN_FIRST[rng.random_range(0..VN_FIRST.len())]),
        "last_name" => json!(VN_LAST[rng.random_range(0..VN_LAST.len())]),
        "en_name" | "english_name" => {
            let f = EN_FIRST[rng.random_range(0..EN_FIRST.len())];
            let l = EN_LAST[rng.random_range(0..EN_LAST.len())];
            json!(format!("{f} {l}"))
        }
        "username" => {
            let f = fold(VN_FIRST[rng.random_range(0..VN_FIRST.len())]).to_lowercase();
            json!(format!("{f}{}", rng.random_range(100..9999)))
        }
        "email" => {
            let f = fold(VN_FIRST[rng.random_range(0..VN_FIRST.len())]).to_lowercase();
            let l = fold(VN_LAST[rng.random_range(0..VN_LAST.len())]).to_lowercase();
            let dom =
                ["gmail.com", "example.com", "outlook.com", "example.com"][rng.random_range(0..4)];
            json!(format!("{l}.{f}{}@{dom}", i + 1))
        }
        "phone" => {
            let prefixes = [
                "090", "091", "093", "096", "097", "098", "032", "035", "070", "083", "088",
            ];
            let p = prefixes[rng.random_range(0..prefixes.len())];
            json!(format!("{p}{:07}", rng.random_range(0..10_000_000u32)))
        }
        "national_id" => {
            let prov = ["001", "079", "048", "031", "092"][rng.random_range(0..5)];
            let gender_century = rng.random_range(0..4);
            let yr = rng.random_range(75..99);
            json!(format!(
                "{prov}{gender_century}{yr:02}{:06}",
                rng.random_range(100000..999999u32)
            ))
        }
        "tax_code" => json!(format!(
            "{:010}",
            rng.random_range(1000000000u64..9999999999u64)
        )),
        "bank" => json!(VN_BANKS[rng.random_range(0..VN_BANKS.len())]),
        "bank_account" => json!(format!(
            "{:012}",
            rng.random_range(100000000000u64..999999999999u64)
        )),
        "address" => {
            let num = rng.random_range(1..350);
            let st = VN_STREETS[rng.random_range(0..VN_STREETS.len())];
            let w = VN_WARDS[rng.random_range(0..VN_WARDS.len())];
            let d = VN_DISTRICTS[rng.random_range(0..VN_DISTRICTS.len())];
            let c = VN_CITIES[rng.random_range(0..VN_CITIES.len())];
            json!(format!("{num} {st}, {w}, {d}, {c}"))
        }
        "ward" => json!(VN_WARDS[rng.random_range(0..VN_WARDS.len())]),
        "district" => json!(VN_DISTRICTS[rng.random_range(0..VN_DISTRICTS.len())]),
        "city" | "province" => json!(VN_CITIES[rng.random_range(0..VN_CITIES.len())]),
        "country" => {
            json!(["Việt Nam", "Singapore", "Nhật Bản", "Hoa Kỳ", "Đức"][rng.random_range(0..5)])
        }
        "company" => json!(COMPANIES[rng.random_range(0..COMPANIES.len())]),
        "job" | "job_title" => json!(JOBS[rng.random_range(0..JOBS.len())]),
        "product" => json!(PRODUCTS[rng.random_range(0..PRODUCTS.len())]),
        "url" => json!(format!(
            "https://example.com/items/{}",
            rng.random_range(1000..99999)
        )),
        "domain" => json!(format!("app{}.example.com", rng.random_range(1..99))),
        "ipv4" | "ip" => json!(format!(
            "{}.{}.{}.{}",
            rng.random_range(11..223),
            rng.random_range(0..255),
            rng.random_range(0..255),
            rng.random_range(1..254)
        )),
        "ipv6" => json!(format!(
            "2001:db8:{:x}:{:x}::{:x}",
            rng.random_range(1..65535u16),
            rng.random_range(1..65535u16),
            rng.random_range(1..65535u16)
        )),
        "mac" => json!(format!(
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            rng.random::<u8>(),
            rng.random::<u8>(),
            rng.random::<u8>(),
            rng.random::<u8>(),
            rng.random::<u8>(),
            rng.random::<u8>()
        )),
        "date" => json!(format!(
            "{:04}-{:02}-{:02}",
            rng.random_range(2020..=2026),
            rng.random_range(1..=12),
            rng.random_range(1..=28)
        )),
        "datetime" => json!(format!(
            "2026-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            rng.random_range(1..=12),
            rng.random_range(1..=28),
            rng.random_range(0..24),
            rng.random_range(0..60),
            rng.random_range(0..60)
        )),
        "timestamp" => json!(rng.random_range(1_700_000_000i64..1_800_000_000i64)),
        "bool" | "boolean" => json!(rng.random_bool(0.5)),
        "number" | "int" | "integer" | "age" => json!(if k == "age" {
            rng.random_range(18..=65)
        } else {
            rng.random_range(1..10_000)
        }),
        "float" | "score" => json!((rng.random_range(0..10000) as f64) / 100.0),
        "price" | "amount" => json!(rng.random_range(10..5_000) * 1000),
        "currency" => json!(["VND", "USD", "EUR", "JPY"][rng.random_range(0..4)]),
        "status" => json!(["active", "pending", "completed", "cancelled"][rng.random_range(0..4)]),
        "category" => json!(
            ["Điện tử", "Gia dụng", "Thời trang", "Phần mềm", "Giáo dục"][rng.random_range(0..5)]
        ),
        "color" | "hex_color" => json!(format!("#{:06x}", rng.random_range(0..=0xFFFFFFu32))),
        "latitude" | "lat" => json!(10.0 + (rng.random_range(0..11000) as f64) / 1000.0),
        "longitude" | "lng" | "lon" => json!(105.0 + (rng.random_range(0..4500) as f64) / 1000.0),
        "password" => json!(format!(
            "P@ss{:06x}!",
            rng.random_range(0x100000..0xFFFFFFu32)
        )),
        "lorem" | "sentence" => {
            let words: Vec<&str> = (0..8)
                .map(|_| LOREM_WORDS[rng.random_range(0..LOREM_WORDS.len())])
                .collect();
            json!(format!("{}.", words.join(" ")))
        }
        _ => json!(format!("{kind}_{i}")),
    }
}

pub(super) fn mock_data_tool(slug: &str, input: &Value) -> Result<Value> {
    use rand::SeedableRng as _;
    let count = u64_or(input, "count", u64_or(input, "rows", 10)).clamp(1, 50_000) as usize;
    let seed = u64_or(input, "seed", 1);
    let null_rate = f64_or(input, "null_rate", 0.0).clamp(0.0, 0.5);
    let preset = str_field(input, &["preset"])
        .unwrap_or("")
        .to_ascii_lowercase();

    let fields: Vec<String> = input
        .get("fields")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .filter(|v: &Vec<String>| !v.is_empty())
        .unwrap_or_else(|| match preset.as_str() {
            "ecommerce" | "orders" => vec![
                "id".into(),
                "name".into(),
                "product".into(),
                "price".into(),
                "status".into(),
                "date".into(),
            ],
            "vietnam_kyc" | "kyc" => vec![
                "id".into(),
                "name".into(),
                "national_id".into(),
                "phone".into(),
                "address".into(),
                "bank".into(),
            ],
            "logs" => vec![
                "uuid".into(),
                "datetime".into(),
                "ipv4".into(),
                "status".into(),
                "url".into(),
            ],
            _ => vec!["id".into(), "name".into(), "email".into(), "city".into()],
        });

    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut rows = Vec::with_capacity(count);
    for i in 0..count {
        let mut obj = Map::new();
        for f in &fields {
            let val = if null_rate > 0.0 && f != "id" && rng.random_bool(null_rate) {
                Value::Null
            } else {
                mock_field_val(f, i, &mut rng)
            };
            obj.insert(f.clone(), val);
        }
        rows.push(Value::Object(obj));
    }

    let arr = Value::Array(rows);
    let fmt = str_field(input, &["format"])
        .unwrap_or(if slug == "mock-csv-generator" {
            "csv"
        } else {
            "json"
        })
        .to_ascii_lowercase();

    match fmt.as_str() {
        "csv" => {
            let mut csv_s = super::json_tools::json_to_csv_opts(&arr, b',', false)?;
            if bool_or(input, "bom", false) {
                csv_s = format!("\u{feff}{csv_s}");
            }
            Ok(json!({"csv": csv_s, "count": count}))
        }
        "ndjson" | "jsonl" => {
            let lines: Vec<String> = arr
                .as_array()
                .map(|a| a.iter().map(|v| v.to_string()).collect())
                .unwrap_or_default();
            Ok(json!({"ndjson": lines.join("\n"), "count": count}))
        }
        "sql" => super::json_tools::json_to_sql_opts(&json!({
            "json": arr.to_string(),
            "table": str_field(input, &["table"]).unwrap_or("mock_data")
        })),
        "typescript" | "ts" => Ok(json!({
            "typescript": super::json_tools::json_to_typescript_opts(&arr, "MockRow", false, false),
            "count": count
        })),
        _ => {
            if slug == "mock-csv-generator" {
                Ok(
                    json!({"csv": super::json_tools::json_to_csv_opts(&arr, b',', false)?, "count": count}),
                )
            } else {
                Ok(json!({"json": arr, "count": count}))
            }
        }
    }
}
