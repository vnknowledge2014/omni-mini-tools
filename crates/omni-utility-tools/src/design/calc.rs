//! Responsive CSS & layout calculators (type scale, fluid scale, spacing scale,
//! aspect ratio, print DPI, clamp(), px/rem, px/vw/vh, column grid, golden ratio).

use crate::common::*;
use omni_utility_core::{Result, ToolError, ToolOutput};
use serde_json::{json, Value};

fn r4(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}

fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn gcd_u64(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd_u64(b, a % b)
    }
}

pub fn run_type_scale(input: &Value, fluid: bool) -> Result<ToolOutput> {
    let base = f64_or(input, "base", 16.0).max(1.0);
    let ratio = f64_or(input, "ratio", 1.25).max(1.01);
    let root = f64_or(input, "root", 16.0).max(1.0);
    let steps_up = u64_or(input, "steps", 6).clamp(1, 12) as i32;
    let steps_down = u64_or(input, "steps_down", 2).clamp(0, 4) as i32;

    let min_base = f64_or(input, "min_base", (base * 0.85).max(12.0)).max(1.0);
    let max_base = f64_or(input, "max_base", base).max(min_base);
    let min_ratio = f64_or(input, "min_ratio", (ratio - 0.1).max(1.05)).max(1.01);
    let max_ratio = f64_or(input, "max_ratio", ratio).max(min_ratio);
    let min_vw = f64_or(input, "min_vw", 360.0).max(100.0);
    let max_vw = f64_or(input, "max_vw", 1280.0).max(min_vw + 1.0);

    let step_name = |i: i32| -> String {
        match i {
            -2 => "2xs".to_owned(),
            -1 => "xs".to_owned(),
            0 => "base".to_owned(),
            1 => "lg".to_owned(),
            2 => "xl".to_owned(),
            k if k > 2 => format!("{k}xl"),
            k => format!("down-{}", -k),
        }
    };

    let mut scale = Vec::new();
    let mut css = Vec::new();
    for i in (-steps_down)..=steps_up {
        let raw_px = base * ratio.powi(i);
        let px = r2(raw_px);
        let rem = r4(raw_px / root);
        let name = step_name(i);
        if fluid {
            let min_px = (min_base * min_ratio.powi(i)).max(10.0);
            let max_px = (max_base * max_ratio.powi(i)).max(min_px);
            let slope = (max_px - min_px) / (max_vw - min_vw);
            let vw_part = r4(slope * 100.0);
            let intercept_rem = r4((min_px - slope * min_vw) / root);
            let clamp_css = format!(
                "clamp({:.4}rem, {:.4}rem + {:.4}vw, {:.4}rem)",
                r4(min_px / root),
                intercept_rem,
                vw_part,
                r4(max_px / root)
            );
            css.push(format!("--fs-{name}: {clamp_css};"));
            scale.push(json!({
                "step": i,
                "name": name,
                "px": px,
                "rem": rem,
                "min_px": r2(min_px),
                "max_px": r2(max_px),
                "clamp": clamp_css
            }));
        } else {
            css.push(format!("--fs-{name}: {rem}rem;"));
            scale.push(json!({"step": i, "name": name, "px": px, "rem": rem}));
        }
    }
    let root_css = format!(":root {{\n  {}\n}}", css.join("\n  "));
    Ok(ToolOutput::json(json!({
        "scale": scale,
        "css": css,
        "root_css": root_css,
        "fluid": fluid,
        "base": base,
        "root": root
    })))
}

pub fn run_spacing(input: &Value) -> Result<ToolOutput> {
    let base = f64_or(input, "base", 4.0).max(0.5);
    let steps = u64_or(input, "steps", 10).clamp(1, 20) as usize;
    let mode = str_field(input, &["mode", "type"])
        .unwrap_or("linear")
        .trim()
        .to_ascii_lowercase();
    let ratio = f64_or(input, "ratio", 1.5).max(1.05);
    let prefix = str_field(input, &["prefix"]).unwrap_or("space");
    let root = f64_or(input, "root", 16.0).max(1.0);

    let mut scale = Vec::with_capacity(steps);
    let mut css_vars = Vec::with_capacity(steps);
    let mut tw_map = serde_json::Map::new();
    let (mut fib_a, mut fib_b) = (1.0_f64, 1.0_f64);

    for i in 1..=steps {
        let px = match mode.as_str() {
            "fibonacci" | "fib" => {
                let cur = fib_a;
                let next = fib_a + fib_b;
                fib_a = fib_b;
                fib_b = next;
                base * cur
            }
            "geometric" | "exp" => base * ratio.powi((i - 1) as i32),
            _ => base * i as f64,
        };
        let px_r = r4(px);
        let rem_r = r4(px / root);
        let var = format!("--{prefix}-{i}");
        css_vars.push(format!("  {var}: {rem_r}rem; /* {px_r}px */"));
        tw_map.insert(i.to_string(), json!(format!("{rem_r}rem")));
        scale.push(json!({"step": i, "px": px_r, "rem": rem_r, "var": var}));
    }

    let css = format!(":root {{\n{}\n}}", css_vars.join("\n"));
    Ok(ToolOutput::json(json!({
        "mode": mode,
        "base": base,
        "scale": scale,
        "css": css,
        "tailwind": tw_map
    })))
}

pub fn run_aspect_ratio(input: &Value) -> Result<ToolOutput> {
    let w = f64_or(input, "width", 16.0);
    let h = f64_or(input, "height", 9.0);
    if w <= 0.0 || h <= 0.0 {
        return Err(ToolError::field("width", "width and height must be > 0"));
    }
    let iw = (w * 1000.0).round() as u64;
    let ih = (h * 1000.0).round() as u64;
    let g = gcd_u64(iw, ih).max(1);
    let rw = iw / g;
    let rh = ih / g;
    let ratio_str = format!("{rw}:{rh}");
    let friendly = match (rw, rh) {
        (16, 9) => "16:9 (HD / Full HD / 4K / YouTube)",
        (9, 16) => "9:16 (Story / Reels / TikTok)",
        (4, 3) => "4:3 (Classic standard / iPad)",
        (3, 2) => "3:2 (DSLR photo)",
        (1, 1) => "1:1 (Square / Instagram)",
        (21, 9) => "21:9 (Ultrawide Cinema)",
        (4, 5) => "4:5 (Instagram Portrait)",
        _ => "Custom",
    };

    let tw = f64_or(input, "target_width", 0.0);
    let th = f64_or(input, "target_height", 0.0);
    let height_for_width = if tw > 0.0 { r4(tw * h / w) } else { 0.0 };
    let width_for_height = if th > 0.0 { r4(th * w / h) } else { 0.0 };

    Ok(ToolOutput::json(json!({
        "ratio": ratio_str,
        "ratio_w": rw,
        "ratio_h": rh,
        "friendly": friendly,
        "decimal": r4(w / h),
        "height_for_width": height_for_width,
        "width_for_height": width_for_height,
        "css": format!("aspect-ratio: {rw} / {rh};")
    })))
}

pub fn run_dpi(input: &Value) -> Result<ToolOutput> {
    let dpi = f64_or(input, "dpi", 300.0);
    if dpi <= 0.0 {
        return Err(ToolError::field("dpi", "dpi must be > 0"));
    }
    let paper = str_field(input, &["paper"])
        .unwrap_or("")
        .to_ascii_uppercase();
    let (paper_w_mm, paper_h_mm) = match paper.as_str() {
        "A3" => (297.0, 420.0),
        "A4" => (210.0, 297.0),
        "A5" => (148.0, 210.0),
        "A6" => (105.0, 148.0),
        "LETTER" => (215.9, 279.4),
        _ => (0.0, 0.0),
    };

    let in_w = f64_or(input, "inches_width", 0.0);
    let in_h = f64_or(input, "inches_height", 0.0);
    let cm_w = f64_or(input, "cm_width", 0.0);
    let cm_h = f64_or(input, "cm_height", 0.0);
    let mm_w = f64_or(input, "mm_width", paper_w_mm);
    let mm_h = f64_or(input, "mm_height", paper_h_mm);

    let (px_w, px_h, inches_w, inches_h) = if in_w > 0.0 && in_h > 0.0 {
        ((in_w * dpi).round(), (in_h * dpi).round(), in_w, in_h)
    } else if cm_w > 0.0 && cm_h > 0.0 {
        let iw = cm_w / 2.54;
        let ih = cm_h / 2.54;
        ((iw * dpi).round(), (ih * dpi).round(), iw, ih)
    } else if mm_w > 0.0 && mm_h > 0.0 {
        let iw = mm_w / 25.4;
        let ih = mm_h / 25.4;
        ((iw * dpi).round(), (ih * dpi).round(), iw, ih)
    } else {
        let pw = f64_or(input, "width", 1920.0).max(1.0);
        let ph = f64_or(input, "height", 1080.0).max(1.0);
        (pw, ph, pw / dpi, ph / dpi)
    };

    let diag_in = f64_or(input, "diagonal", f64_or(input, "inches", 0.0));
    let screen_ppi = if diag_in > 0.0 {
        Some(r2((px_w * px_w + px_h * px_h).sqrt() / diag_in))
    } else {
        None
    };

    let quality = if dpi >= 300.0 {
        "Excellent (Sharp print quality)"
    } else if dpi >= 150.0 {
        "Good (Poster / Banner)"
    } else {
        "Low (Suitable for screen / distant viewing only)"
    };

    Ok(ToolOutput::json(json!({
        "pixels": [px_w, px_h],
        "inches": [r4(inches_w), r4(inches_h)],
        "cm": [r4(inches_w * 2.54), r4(inches_h * 2.54)],
        "mm": [r2(inches_w * 25.4), r2(inches_h * 25.4)],
        "dpi": dpi,
        "megapixels": r2(px_w * px_h / 1_000_000.0),
        "screen_ppi": screen_ppi,
        "quality": quality
    })))
}

pub fn run_clamp(input: &Value) -> Result<ToolOutput> {
    let min_px = f64_or(input, "min", 16.0);
    let max_px = f64_or(input, "max", 24.0);
    let min_vw = f64_or(input, "min_vw", 360.0);
    let max_vw = f64_or(input, "max_vw", 1280.0);
    let root = f64_or(input, "root", 16.0);
    let prop = str_field(input, &["property"]).unwrap_or("font-size");
    if max_vw <= min_vw {
        return Err(ToolError::field(
            "max_vw",
            "max_vw must be greater than min_vw",
        ));
    }
    if root <= 0.0 {
        return Err(ToolError::field("root", "root must be > 0"));
    }
    let slope = (max_px - min_px) / (max_vw - min_vw);
    let vw_part = r4(slope * 100.0);
    let intercept_rem = r4((min_px - slope * min_vw) / root);
    let min_rem = r4(min_px / root);
    let max_rem = r4(max_px / root);
    let (lo, hi) = if min_rem <= max_rem {
        (min_rem, max_rem)
    } else {
        (max_rem, min_rem)
    };
    let sign = if intercept_rem >= 0.0 { "+" } else { "-" };
    let abs_int = intercept_rem.abs();
    let clamp_expr = format!("clamp({lo}rem, {vw_part}vw {sign} {abs_int}rem, {hi}rem)");
    Ok(ToolOutput::json(json!({
        "clamp": clamp_expr,
        "css": format!("{prop}: {clamp_expr};"),
        "min_rem": lo,
        "max_rem": hi,
        "slope_vw": vw_part,
        "intercept_rem": intercept_rem
    })))
}

pub fn run_px_rem(input: &Value) -> Result<ToolOutput> {
    let root = f64_or(input, "root", 16.0);
    if root <= 0.0 {
        return Err(ToolError::field("root", "root must be > 0"));
    }
    if let Some(css_text) = str_field(input, &["css", "text"]) {
        let re = regex::Regex::new(r"(-?\d+(?:\.\d+)?)px\b").expect("regex");
        let converted = re
            .replace_all(css_text, |caps: &regex::Captures| {
                let px: f64 = caps[1].parse().unwrap_or(0.0);
                format!("{}rem", r4(px / root))
            })
            .into_owned();
        return Ok(ToolOutput::json(json!({"text": converted, "root": root})));
    }
    if let Some(rem_v) = input.get("rem").and_then(Value::as_f64) {
        let px = r4(rem_v * root);
        return Ok(ToolOutput::json(
            json!({"px": px, "rem": rem_v, "css": format!("{px}px"), "root": root}),
        ));
    }
    let px = f64_or(input, "px", 16.0);
    let rem = r4(px / root);
    let table: Vec<Value> = [8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 32.0, 48.0]
        .iter()
        .map(|&p| json!({"px": p, "rem": r4(p / root)}))
        .collect();
    Ok(ToolOutput::json(
        json!({"px": px, "rem": rem, "css": format!("{rem}rem"), "root": root, "table": table}),
    ))
}

pub fn run_px_vw(input: &Value) -> Result<ToolOutput> {
    let vw_width = f64_or(input, "viewport", f64_or(input, "viewport_width", 1440.0));
    let vh_height = f64_or(input, "viewport_height", 900.0);
    if vw_width <= 0.0 || vh_height <= 0.0 {
        return Err(ToolError::field("viewport", "viewport must be > 0"));
    }
    if let Some(vw_in) = input.get("vw").and_then(Value::as_f64) {
        let px = r4(vw_in * vw_width / 100.0);
        return Ok(ToolOutput::json(
            json!({"vw": vw_in, "px": px, "css": format!("{px}px")}),
        ));
    }
    if let Some(vh_in) = input.get("vh").and_then(Value::as_f64) {
        let px = r4(vh_in * vh_height / 100.0);
        return Ok(ToolOutput::json(
            json!({"vh": vh_in, "px": px, "css": format!("{px}px")}),
        ));
    }
    let px = f64_or(input, "px", 16.0);
    let vw = (px / vw_width * 100.0 * 100000.0).round() / 100000.0;
    let vh = (px / vh_height * 100.0 * 100000.0).round() / 100000.0;
    let devices: Vec<Value> = [375.0, 768.0, 1024.0, 1280.0, 1440.0, 1920.0]
        .iter()
        .map(|&w| json!({"viewport": w, "vw": (px / w * 100.0 * 10000.0).round() / 10000.0}))
        .collect();
    Ok(ToolOutput::json(json!({
        "px": px,
        "vw": vw,
        "vh": vh,
        "css": format!("{vw}vw"),
        "css_vh": format!("{vh}vh"),
        "devices": devices
    })))
}

pub fn run_grid(input: &Value) -> Result<ToolOutput> {
    let width = f64_or(input, "width", 1200.0);
    let cols = f64_or(input, "columns", 12.0).max(1.0);
    let gap = f64_or(input, "gap", 24.0);
    let margin = f64_or(input, "margin", 0.0);
    if width <= 0.0 || gap < 0.0 || margin < 0.0 {
        return Err(ToolError::field("width", "invalid grid parameters"));
    }
    let inner = width - 2.0 * margin;
    let col = (inner - gap * (cols - 1.0)) / cols;
    if col <= 0.0 {
        return Err(ToolError::field(
            "gap",
            "gap is too large; column width <= 0",
        ));
    }
    let cols_i = cols.round() as usize;
    let spans: Vec<Value> = (1..=cols_i.min(24))
        .map(|s| {
            let span_px = col * s as f64 + gap * (s - 1) as f64;
            json!({
                "span": s,
                "px": r2(span_px),
                "percent": r4(span_px / inner * 100.0)
            })
        })
        .collect();
    let container_css = format!(
        ".container {{\n  max-width: {width}px;\n  margin: 0 auto;\n  padding: 0 {margin}px;\n  display: grid;\n  grid-template-columns: repeat({cols_i}, minmax(0, 1fr));\n  gap: {gap}px;\n}}"
    );
    Ok(ToolOutput::json(json!({
        "column_width": r2(col),
        "inner_width": r2(inner),
        "gap": gap,
        "margin": margin,
        "columns": cols_i,
        "grid": format!("repeat({cols_i}, minmax(0, 1fr))"),
        "spans": spans,
        "css": container_css
    })))
}

pub fn run_golden(input: &Value) -> Result<ToolOutput> {
    let n = f64_or(input, "n", f64_or(input, "value", 100.0));
    if n <= 0.0 {
        return Err(ToolError::field("n", "value must be > 0"));
    }
    let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let larger = r4(n * phi);
    let smaller = r4(n / phi);
    let split_major = smaller;
    let split_minor = r4(n - split_major);
    Ok(ToolOutput::json(json!({
        "value": r4(n * phi),
        "larger": larger,
        "smaller": smaller,
        "split_major": split_major,
        "split_minor": split_minor,
        "phi": phi,
        "steps": (1..=6).map(|i| r4(n * phi.powi(i))).collect::<Vec<_>>(),
        "css": "grid-template-columns: 1.618fr 1fr;"
    })))
}
