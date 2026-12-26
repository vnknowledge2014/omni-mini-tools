//! SVG tools (smooth Bézier blob, quick_xml AST optimizer, Event::Empty-safe inspector + security scan,
//! usvg font-backed converter to PNG/JPG/WebP/Data-URI/CSS/JSX/TSX) and Font tools (134 VN glyph coverage,
//! 37-font Vietnamese-safe pairing catalog).

use super::color::{parse_color, parse_color_str, Rgb};
use crate::common::*;
use omni_utility_core::{Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use rand::{Rng as _, SeedableRng as _};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use std::sync::LazyLock;

static RE_FONT_SRC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("regex"));

const VN_CHARS_134: &str = "áàảãạăắằẳẵặâấầẩẫậéèẻẽẹêếềểễệíìỉĩịóòỏõọôốồổỗộơớờởỡợúùủũụưứừửữựýỳỷỹỵđ\
ÁÀẢÃẠĂẮẰẲẴẶÂẤẦẨẪẬÉÈẺẼẸÊẾỀỂỄỆÍÌỈĨỊÓÒỎÕỌÔỐỒỔỖỘƠỚỜỞỠỢÚÙỦŨỤƯỨỪỬỮỰÝỲỶỸỴĐ";

pub fn run_blob(input: &Value) -> Result<ToolOutput> {
    let c = parse_color(input, &["color", "fill"])?;
    let size = u64_or(input, "size", 600).clamp(64, 4096);
    let n = u64_or(input, "points", u64_or(input, "complexity", 6)).clamp(3, 16) as usize;
    let mut irreg = input
        .get("irregularity")
        .or_else(|| input.get("contrast"))
        .or_else(|| input.get("randomness"))
        .and_then(Value::as_f64)
        .unwrap_or(0.35);
    if irreg > 1.0 {
        irreg /= 100.0;
    }
    irreg = irreg.clamp(0.0, 0.8);
    let seed = u64_or(input, "seed", 3);
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);

    let mut pts = Vec::with_capacity(n);
    let mut radii = Vec::with_capacity(n);
    for i in 0..n {
        let angle = std::f64::consts::TAU * i as f64 / n as f64;
        let jitter: f64 = rng.random_range(-1.0..=1.0);
        let r = (74.0 * (1.0 + irreg * jitter * 0.45)).clamp(24.0, 92.0);
        radii.push(r);
        pts.push((100.0 + angle.cos() * r, 100.0 + angle.sin() * r));
    }

    // Periodic Catmull-Rom spline converted to smooth closed cubic Bezier segments
    let mut d = format!("M{:.2},{:.2}", pts[0].0, pts[0].1);
    for i in 0..n {
        let p0 = pts[(i + n - 1) % n];
        let p1 = pts[i];
        let p2 = pts[(i + 1) % n];
        let p3 = pts[(i + 2) % n];
        let cp1x = p1.0 + (p2.0 - p0.0) / 6.0;
        let cp1y = p1.1 + (p2.1 - p0.1) / 6.0;
        let cp2x = p2.0 - (p3.0 - p1.0) / 6.0;
        let cp2y = p2.1 - (p3.1 - p1.1) / 6.0;
        d.push_str(&format!(
            " C{cp1x:.2},{cp1y:.2} {cp2x:.2},{cp2y:.2} {:.2},{:.2}",
            p2.0, p2.1
        ));
    }
    d.push_str(" Z");

    let pct = |idx: usize, base: f64| -> u64 {
        let r = radii[idx % radii.len()];
        (base + (r - 60.0) * 0.6).round().clamp(18.0, 82.0) as u64
    };
    let border_radius = format!(
        "{}% {}% {}% {}% / {}% {}% {}% {}%",
        pct(0, 48.0),
        pct(1, 52.0),
        pct(2, 58.0),
        pct(3, 42.0),
        pct(4 % n, 54.0),
        pct(5 % n, 46.0),
        pct(1 % n, 52.0),
        pct(2 % n, 48.0)
    );
    let css = format!(
        ".blob {{\n  background: {};\n  border-radius: {border_radius};\n}}",
        c.hex()
    );

    let grad_opt = parse_color(input, &["color2"])
        .ok()
        .filter(|_| bool_or(input, "gradient", true));
    let (defs, fill_attr) = if let Some(c2) = grad_opt {
        (
            format!(
                r##"<defs><linearGradient id="blobGrad" x1="0%" y1="0%" x2="100%" y2="100%"><stop offset="0%" stop-color="{}"/><stop offset="100%" stop-color="{}"/></linearGradient></defs>"##,
                c.hex(),
                c2.hex()
            ),
            "url(#blobGrad)".to_owned(),
        )
    } else {
        (String::new(), c.hex())
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 200 200">{defs}<path fill="{fill_attr}" d="{d}"/></svg>"#
    );

    Ok(ToolOutput {
        result: json!({
            "size": size,
            "points": n,
            "irregularity": irreg,
            "path": d,
            "border_radius": border_radius,
            "css": css,
            "svg": svg
        }),
        artifacts: vec![Artifact::new("blob.svg", "image/svg+xml", svg.into_bytes())],
        warnings: Vec::new(),
    })
}

fn round_number_tokens(src: &str, precision: usize) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    let n = bytes.len();
    while i < n {
        let b = bytes[i];
        let is_num_start = b.is_ascii_digit()
            || (b == b'.' && i + 1 < n && bytes[i + 1].is_ascii_digit())
            || (b == b'-' && i + 1 < n && (bytes[i + 1].is_ascii_digit() || bytes[i + 1] == b'.'));
        if is_num_start {
            let start = i;
            if b == b'-' {
                i += 1;
            }
            while i < n && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let mut has_dot = false;
            if i < n && bytes[i] == b'.' {
                has_dot = true;
                i += 1;
                while i < n && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < n && (bytes[i] == b'e' || bytes[i] == b'E') {
                let exp_pos = i;
                i += 1;
                if i < n && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
                let d0 = i;
                while i < n && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i == d0 {
                    i = exp_pos;
                }
            }
            let raw_num = &src[start..i];
            if has_dot {
                if let Ok(v) = raw_num.parse::<f64>() {
                    let factor = 10_f64.powi(precision as i32);
                    let rounded = (v * factor).round() / factor;
                    let formatted = format!("{rounded:.precision$}");
                    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
                    out.push_str(if trimmed == "-0" || trimmed.is_empty() {
                        "0"
                    } else {
                        trimmed
                    });
                    continue;
                }
            }
            out.push_str(raw_num);
        } else {
            let ch = src[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn is_numeric_svg_attr(name: &str) -> bool {
    matches!(
        name,
        "d" | "points"
            | "x"
            | "y"
            | "x1"
            | "y1"
            | "x2"
            | "y2"
            | "cx"
            | "cy"
            | "r"
            | "rx"
            | "ry"
            | "width"
            | "height"
            | "viewBox"
            | "stroke-width"
            | "transform"
    )
}

fn should_strip_attr(name: &str) -> bool {
    name.starts_with("inkscape:")
        || name.starts_with("sodipodi:")
        || name.starts_with("xmlns:inkscape")
        || name.starts_with("xmlns:sodipodi")
        || name.starts_with("xmlns:sketch")
        || name == "data-name"
}

pub fn run_svg_optimizer(input: &Value) -> Result<ToolOutput> {
    let raw = str_field(input, &["svg", "text", "content"])
        .ok_or_else(|| ToolError::field("svg", "missing SVG"))?;
    let precision = u64_or(input, "precision", 2).clamp(0, 6) as usize;
    let remove_comments = bool_or(input, "remove_comments", true);
    let remove_metadata = bool_or(input, "remove_metadata", true);

    let mut reader = quick_xml::Reader::from_str(raw);
    let mut writer = quick_xml::Writer::new(Vec::new());
    let mut skip_depth = 0usize;
    let mut in_text = 0usize;

    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(e)) => {
                let qname = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if skip_depth > 0 {
                    skip_depth += 1;
                    continue;
                }
                if remove_metadata && matches!(qname.as_str(), "metadata" | "sodipodi:namedview") {
                    skip_depth = 1;
                    continue;
                }
                if matches!(qname.as_str(), "text" | "tspan") {
                    in_text += 1;
                }
                let mut elem = quick_xml::events::BytesStart::new(qname.clone());
                for attr in e.attributes().flatten() {
                    let k = String::from_utf8_lossy(attr.key.as_ref()).into_owned();
                    if should_strip_attr(&k) {
                        continue;
                    }
                    let val = attr.unescape_value().map_or_else(
                        |_| String::from_utf8_lossy(&attr.value).to_string(),
                        |c| c.into_owned(),
                    );
                    let final_val = if is_numeric_svg_attr(&k) {
                        round_number_tokens(&val, precision)
                    } else {
                        val
                    };
                    elem.push_attribute((k.as_str(), final_val.as_str()));
                }
                writer
                    .write_event(quick_xml::events::Event::Start(elem))
                    .map_err(|err| ToolError::new(ErrorCode::EncodeError, err.to_string()))?;
            }
            Ok(quick_xml::events::Event::Empty(e)) => {
                if skip_depth > 0 {
                    continue;
                }
                let qname = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if remove_metadata && matches!(qname.as_str(), "metadata" | "sodipodi:namedview") {
                    continue;
                }
                let mut elem = quick_xml::events::BytesStart::new(qname);
                for attr in e.attributes().flatten() {
                    let k = String::from_utf8_lossy(attr.key.as_ref()).into_owned();
                    if should_strip_attr(&k) {
                        continue;
                    }
                    let val = attr.unescape_value().map_or_else(
                        |_| String::from_utf8_lossy(&attr.value).to_string(),
                        |c| c.into_owned(),
                    );
                    let final_val = if is_numeric_svg_attr(&k) {
                        round_number_tokens(&val, precision)
                    } else {
                        val
                    };
                    elem.push_attribute((k.as_str(), final_val.as_str()));
                }
                writer
                    .write_event(quick_xml::events::Event::Empty(elem))
                    .map_err(|err| ToolError::new(ErrorCode::EncodeError, err.to_string()))?;
            }
            Ok(quick_xml::events::Event::End(e)) => {
                if skip_depth > 0 {
                    skip_depth -= 1;
                    continue;
                }
                let qname = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if matches!(qname.as_str(), "text" | "tspan") {
                    in_text = in_text.saturating_sub(1);
                }
                writer
                    .write_event(quick_xml::events::Event::End(
                        quick_xml::events::BytesEnd::new(qname),
                    ))
                    .map_err(|err| ToolError::new(ErrorCode::EncodeError, err.to_string()))?;
            }
            Ok(quick_xml::events::Event::Text(t)) => {
                if skip_depth > 0 {
                    continue;
                }
                let txt = t.unescape().unwrap_or_default().into_owned();
                if in_text > 0 {
                    writer
                        .write_event(quick_xml::events::Event::Text(
                            quick_xml::events::BytesText::new(&txt),
                        ))
                        .map_err(|err| ToolError::new(ErrorCode::EncodeError, err.to_string()))?;
                } else {
                    let collapsed = RE_FONT_SRC.replace_all(txt.trim(), " ");
                    if !collapsed.is_empty() {
                        writer
                            .write_event(quick_xml::events::Event::Text(
                                quick_xml::events::BytesText::new(&collapsed),
                            ))
                            .map_err(|err| {
                                ToolError::new(ErrorCode::EncodeError, err.to_string())
                            })?;
                    }
                }
            }
            Ok(quick_xml::events::Event::CData(c)) => {
                if skip_depth == 0 {
                    writer
                        .write_event(quick_xml::events::Event::CData(c))
                        .map_err(|err| ToolError::new(ErrorCode::EncodeError, err.to_string()))?;
                }
            }
            Ok(quick_xml::events::Event::Comment(cm)) => {
                if skip_depth == 0 && !remove_comments {
                    writer
                        .write_event(quick_xml::events::Event::Comment(cm))
                        .map_err(|err| ToolError::new(ErrorCode::EncodeError, err.to_string()))?;
                }
            }
            Ok(
                quick_xml::events::Event::Decl(_)
                | quick_xml::events::Event::DocType(_)
                | quick_xml::events::Event::PI(_),
            ) => {}
            Ok(quick_xml::events::Event::Eof) => break,
            Err(e) => return Err(ToolError::field("svg", format!("SVG error: {e}"))),
        }
    }

    let mut optimized = String::from_utf8(writer.into_inner())
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    if bool_or(input, "remove_empty_groups", true) {
        loop {
            let next = optimized.replace("<g></g>", "").replace("<g/>", "");
            if next.len() == optimized.len() {
                break;
            }
            optimized = next;
        }
    }
    let before = raw.len();
    let after = optimized.len();
    let saved_pct = if before > 0 {
        ((before as f64 - after as f64) / before as f64 * 1000.0).round() / 10.0
    } else {
        0.0
    };
    Ok(ToolOutput::json(json!({
        "text": optimized,
        "bytes_before": before,
        "bytes_after": after,
        "saved_bytes": before as isize - after as isize,
        "saved_percent": saved_pct
    })))
}

pub fn run_svg_analyzer(input: &Value) -> Result<ToolOutput> {
    let raw = str_field(input, &["svg", "text", "content"])
        .ok_or_else(|| ToolError::field("svg", "missing SVG"))?;
    let mut reader = quick_xml::Reader::from_str(raw);
    let mut elements = 0usize;
    let mut paths = 0usize;
    let mut texts = 0usize;
    let mut path_commands = 0usize;
    let mut depth = 0usize;
    let mut max_depth = 0usize;
    let mut view_box: Option<String> = None;
    let mut colors = BTreeSet::new();
    let mut ids = Vec::new();
    let mut tag_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut security_warnings = Vec::new();

    let inspect_attrs = |e: &quick_xml::events::BytesStart,
                         tag: &str,
                         view_box: &mut Option<String>,
                         colors: &mut BTreeSet<String>,
                         ids: &mut Vec<String>,
                         path_commands: &mut usize,
                         security_warnings: &mut Vec<String>| {
        if tag.eq_ignore_ascii_case("script") {
            security_warnings.push("Detected <script> tag in SVG".to_owned());
        } else if tag.eq_ignore_ascii_case("foreignobject") {
            security_warnings.push("Detected <foreignObject> that may contain HTML".to_owned());
        }
        for attr in e.attributes().flatten() {
            let k = String::from_utf8_lossy(attr.key.as_ref()).into_owned();
            let v = attr.unescape_value().map_or_else(
                |_| String::from_utf8_lossy(&attr.value).to_string(),
                |c| c.into_owned(),
            );
            let kl = k.to_ascii_lowercase();
            if kl.starts_with("on") && kl.len() > 2 {
                security_warnings.push(format!(
                    "Dangerous event handler attribute `{k}` on <{tag}>"
                ));
            }
            if (kl == "href" || kl == "xlink:href")
                && (v.trim().to_ascii_lowercase().starts_with("javascript:")
                    || v.trim().to_ascii_lowercase().starts_with("data:text/html"))
            {
                security_warnings.push(format!("Link `{k}` contains dangerous payload"));
            }
            match k.as_str() {
                "viewBox" if view_box.is_none() => *view_box = Some(v),
                "id" => ids.push(v),
                "fill" | "stroke" | "stop-color" => {
                    let tv = v.trim();
                    if !tv.is_empty() && tv != "none" && !tv.starts_with("url(") {
                        colors.insert(tv.to_owned());
                    }
                }
                "d" if tag == "path" => {
                    *path_commands += v
                        .chars()
                        .filter(|c| {
                            matches!(
                                c,
                                'M' | 'm'
                                    | 'L'
                                    | 'l'
                                    | 'H'
                                    | 'h'
                                    | 'V'
                                    | 'v'
                                    | 'C'
                                    | 'c'
                                    | 'S'
                                    | 's'
                                    | 'Q'
                                    | 'q'
                                    | 'T'
                                    | 't'
                                    | 'A'
                                    | 'a'
                                    | 'Z'
                                    | 'z'
                            )
                        })
                        .count();
                }
                _ => {}
            }
        }
    };

    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(e)) => {
                depth += 1;
                max_depth = max_depth.max(depth);
                elements += 1;
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                *tag_counts.entry(tag.clone()).or_insert(0) += 1;
                match tag.as_str() {
                    "path" => paths += 1,
                    "text" => texts += 1,
                    _ => {}
                }
                inspect_attrs(
                    &e,
                    &tag,
                    &mut view_box,
                    &mut colors,
                    &mut ids,
                    &mut path_commands,
                    &mut security_warnings,
                );
            }
            Ok(quick_xml::events::Event::Empty(e)) => {
                max_depth = max_depth.max(depth + 1);
                elements += 1;
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                *tag_counts.entry(tag.clone()).or_insert(0) += 1;
                match tag.as_str() {
                    "path" => paths += 1,
                    "text" => texts += 1,
                    _ => {}
                }
                inspect_attrs(
                    &e,
                    &tag,
                    &mut view_box,
                    &mut colors,
                    &mut ids,
                    &mut path_commands,
                    &mut security_warnings,
                );
            }
            Ok(quick_xml::events::Event::End(_)) => {
                depth = depth.saturating_sub(1);
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Err(e) => return Err(ToolError::field("svg", format!("SVG error: {e}"))),
            _ => {}
        }
    }

    let tree = resvg::usvg::Tree::from_str(raw, &usvg_options())
        .map_err(|e| ToolError::field("svg", e.to_string()))?;
    Ok(ToolOutput::json(json!({
        "elements": elements,
        "paths": paths,
        "texts": texts,
        "path_commands": path_commands,
        "max_depth": max_depth,
        "viewBox": view_box,
        "width": tree.size().width(),
        "height": tree.size().height(),
        "colors": colors.into_iter().collect::<Vec<_>>(),
        "ids": ids,
        "tags": tag_counts,
        "security_warnings": security_warnings,
        "safe": security_warnings.is_empty(),
        "bytes": raw.len()
    })))
}

fn recolor_svg(raw: &str, new_color: &str) -> String {
    let mut reader = quick_xml::Reader::from_str(raw);
    let mut writer = quick_xml::Writer::new(Vec::new());
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(e)) => {
                let qname = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let mut elem = quick_xml::events::BytesStart::new(qname);
                for attr in e.attributes().flatten() {
                    let k = String::from_utf8_lossy(attr.key.as_ref()).into_owned();
                    let v = attr.unescape_value().unwrap_or_default().into_owned();
                    if (k == "fill" || k == "stroke") && v != "none" && !v.starts_with("url(") {
                        elem.push_attribute((k.as_str(), new_color));
                    } else {
                        elem.push_attribute((k.as_str(), v.as_str()));
                    }
                }
                let _ = writer.write_event(quick_xml::events::Event::Start(elem));
            }
            Ok(quick_xml::events::Event::Empty(e)) => {
                let qname = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let mut elem = quick_xml::events::BytesStart::new(qname);
                for attr in e.attributes().flatten() {
                    let k = String::from_utf8_lossy(attr.key.as_ref()).into_owned();
                    let v = attr.unescape_value().unwrap_or_default().into_owned();
                    if (k == "fill" || k == "stroke") && v != "none" && !v.starts_with("url(") {
                        elem.push_attribute((k.as_str(), new_color));
                    } else {
                        elem.push_attribute((k.as_str(), v.as_str()));
                    }
                }
                let _ = writer.write_event(quick_xml::events::Event::Empty(elem));
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(ev) => {
                let _ = writer.write_event(ev);
            }
            Err(_) => return raw.to_owned(),
        }
    }
    String::from_utf8(writer.into_inner()).unwrap_or_else(|_| raw.to_owned())
}

fn unpremultiply_pixmap(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for px in data.as_chunks::<4>().0 {
        let a = px[3];
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            out.extend_from_slice(px);
        } else {
            let af = f32::from(a) / 255.0;
            out.push((f32::from(px[0]) / af).round().clamp(0.0, 255.0) as u8);
            out.push((f32::from(px[1]) / af).round().clamp(0.0, 255.0) as u8);
            out.push((f32::from(px[2]) / af).round().clamp(0.0, 255.0) as u8);
            out.push(a);
        }
    }
    out
}

pub fn run_svg_converter(input: &Value) -> Result<ToolOutput> {
    let raw = str_field(input, &["svg", "text", "content"])
        .ok_or_else(|| ToolError::field("svg", "missing SVG"))?;
    let svg_src = if let Some(col_s) = str_field(input, &["replace_color", "recolor", "color"]) {
        let col = parse_color_str(col_s, "replace_color")?;
        recolor_svg(raw, &col.hex6())
    } else {
        raw.to_owned()
    };

    let tree = resvg::usvg::Tree::from_str(&svg_src, &usvg_options())
        .map_err(|e| ToolError::field("svg", format!("invalid SVG: {e}")))?;
    let scale = input
        .get("scale")
        .and_then(Value::as_f64)
        .unwrap_or(1.0)
        .clamp(0.1, 16.0) as f32;
    let tw = tree.size().width().max(1.0);
    let th = tree.size().height().max(1.0);
    let eff_scale = scale.min(4096.0 / tw).min(4096.0 / th).max(0.001);
    let w = (tw * eff_scale).round().clamp(1.0, 4096.0) as u32;
    let h = (th * eff_scale).round().clamp(1.0, 4096.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| ToolError::new(ErrorCode::Internal, "failed to create pixmap"))?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(eff_scale, eff_scale),
        &mut pixmap.as_mut(),
    );

    let data_uri = format!("data:image/svg+xml;base64,{}", b64(svg_src.as_bytes()));
    let css_bg = format!("background-image: url(\"{data_uri}\");");
    let comp = str_field(input, &["component_name", "component"]).unwrap_or("SvgIcon");
    let jsx_body = svg_src.replacen("<svg", "<svg {...props}", 1);
    let jsx = format!("export function {comp}(props) {{\n  return (\n    {jsx_body}\n  );\n}}");
    let tsx = format!("import type {{ SVGProps }} from 'react';\n\nexport function {comp}(props: SVGProps<SVGSVGElement>) {{\n  return (\n    {jsx_body}\n  );\n}}");

    let format = str_field(input, &["format"])
        .unwrap_or("png")
        .trim()
        .to_ascii_lowercase();
    let quality = u64_or(input, "quality", 88).clamp(1, 100) as f32;
    let rgba = unpremultiply_pixmap(pixmap.data());

    let artifact = match format.as_str() {
        "jpg" | "jpeg" => {
            let bg = parse_color(input, &["background"]).unwrap_or(Rgb {
                r: 255,
                g: 255,
                b: 255,
                a: 1.0,
                has_alpha: false,
            });
            let mut rgb_buf = image::RgbImage::new(w, h);
            for (idx, p) in rgba.as_chunks::<4>().0.iter().enumerate() {
                let x = (idx as u32) % w;
                let y = (idx as u32) / w;
                let a = f32::from(p[3]) / 255.0;
                let inv = 1.0 - a;
                let r = (f32::from(p[0]) * a + f32::from(bg.r) * inv).round() as u8;
                let g = (f32::from(p[1]) * a + f32::from(bg.g) * inv).round() as u8;
                let b = (f32::from(p[2]) * a + f32::from(bg.b) * inv).round() as u8;
                rgb_buf.put_pixel(x, y, image::Rgb([r, g, b]));
            }
            let mut bytes = Vec::new();
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality as u8);
            image::DynamicImage::ImageRgb8(rgb_buf)
                .write_with_encoder(enc)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            Artifact::new("image.jpg", "image/jpeg", bytes)
        }
        "webp" => {
            let encoded = webp::Encoder::from_rgba(&rgba, w, h).encode(quality);
            Artifact::new("image.webp", "image/webp", encoded.to_vec())
        }
        "svg" => Artifact::new("image.svg", "image/svg+xml", svg_src.as_bytes().to_vec()),
        _ => {
            let mut png = Vec::new();
            let img = image::RgbaImage::from_raw(w, h, rgba)
                .ok_or_else(|| ToolError::new(ErrorCode::Internal, "image buffer error"))?;
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            Artifact::new("image.png", "image/png", png)
        }
    };

    Ok(ToolOutput {
        result: json!({
            "width": w,
            "height": h,
            "format": format,
            "data_uri": data_uri,
            "css_background": css_bg,
            "jsx": jsx,
            "tsx": tsx,
            "svg": svg_src
        }),
        artifacts: vec![artifact],
        warnings: Vec::new(),
    })
}

fn check_vietnamese_coverage(face: &ttf_parser::Face<'_>) -> (usize, usize, Vec<String>) {
    let mut covered = 0usize;
    let mut missing = Vec::new();
    let total = VN_CHARS_134.chars().count();
    for ch in VN_CHARS_134.chars() {
        if face.glyph_index(ch).is_some() {
            covered += 1;
        } else {
            missing.push(ch.to_string());
        }
    }
    (covered, total, missing)
}

pub fn run_font_inspector(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let font_bytes = bytes(input, opts)?;
    let face = ttf_parser::Face::parse(&font_bytes, 0)
        .map_err(|e| ToolError::field("file", format!("invalid font: {e}")))?;
    let name_by_id = |id: u16| -> Option<String> {
        face.names()
            .into_iter()
            .find(|n| n.name_id == id)
            .and_then(|n| n.to_string())
    };
    let family = name_by_id(ttf_parser::name_id::FAMILY).unwrap_or_else(|| "Unknown".to_owned());
    let subfamily =
        name_by_id(ttf_parser::name_id::SUBFAMILY).unwrap_or_else(|| "Regular".to_owned());
    let full_name = name_by_id(ttf_parser::name_id::FULL_NAME).unwrap_or_else(|| family.clone());
    let postscript = name_by_id(ttf_parser::name_id::POST_SCRIPT_NAME).unwrap_or_default();
    let version = name_by_id(ttf_parser::name_id::VERSION).unwrap_or_default();
    let copyright = name_by_id(ttf_parser::name_id::COPYRIGHT_NOTICE).unwrap_or_default();
    let designer = name_by_id(ttf_parser::name_id::DESIGNER).unwrap_or_default();
    let license = name_by_id(ttf_parser::name_id::LICENSE).unwrap_or_default();

    let mut names = Vec::new();
    for i in 0..face.names().len() {
        if let Some(n) = face.names().get(i).and_then(|n| n.to_string()) {
            if !names.contains(&n) {
                names.push(n);
            }
        }
    }
    let (vn_cov, vn_tot, vn_missing) = check_vietnamese_coverage(&face);

    let mut ot_features = BTreeSet::new();
    if let Some(gsub) = face.tables().gsub {
        for feat in gsub.features {
            ot_features.insert(feat.tag.to_string());
        }
    }
    if let Some(gpos) = face.tables().gpos {
        for feat in gpos.features {
            ot_features.insert(feat.tag.to_string());
        }
    }
    let var_axes: Vec<Value> = face
        .variation_axes()
        .into_iter()
        .map(|ax| {
            json!({
                "tag": ax.tag.to_string(),
                "min": ax.min_value,
                "default": ax.def_value,
                "max": ax.max_value
            })
        })
        .collect();
    let font_face_css = format!(
        "@font-face {{\n  font-family: '{}';\n  src: url('font.ttf') format('truetype');\n  font-weight: {};\n  font-style: {};\n  font-display: swap;\n}}",
        family,
        face.weight().to_number(),
        if face.is_italic() { "italic" } else { "normal" }
    );

    Ok(ToolOutput::json(json!({
        "family": family,
        "subfamily": subfamily,
        "full_name": full_name,
        "postscript_name": postscript,
        "version": version,
        "copyright": copyright,
        "designer": designer,
        "license": license,
        "glyphs": face.number_of_glyphs(),
        "units_per_em": face.units_per_em(),
        "ascender": face.ascender(),
        "descender": face.descender(),
        "line_gap": face.line_gap(),
        "x_height": face.x_height(),
        "cap_height": face.capital_height(),
        "weight": face.weight().to_number(),
        "style": if face.is_italic() { "italic" } else { "normal" },
        "bold": face.is_bold(),
        "is_variable": face.is_variable(),
        "variation_axes": var_axes,
        "opentype_features": ot_features.into_iter().collect::<Vec<_>>(),
        "vietnamese_supported": vn_missing.is_empty(),
        "vietnamese_coverage_count": vn_cov,
        "vietnamese_total": vn_tot,
        "vietnamese_percent": ((vn_cov as f64 / vn_tot as f64) * 1000.0).round() / 10.0,
        "vietnamese_missing": vn_missing,
        "font_face_css": font_face_css,
        "names": names
    })))
}

struct FontCatalogEntry {
    name: &'static str,
    category: &'static str,
    mood: &'static str,
    vn_supported: bool,
    fallback: &'static str,
}

const FONT_CATALOG: &[FontCatalogEntry] = &[
    // Serif (VN-supported)
    FontCatalogEntry {
        name: "Playfair Display",
        category: "serif",
        mood: "luxury",
        vn_supported: true,
        fallback: "Georgia, serif",
    },
    FontCatalogEntry {
        name: "Merriweather",
        category: "serif",
        mood: "editorial",
        vn_supported: true,
        fallback: "Georgia, serif",
    },
    FontCatalogEntry {
        name: "Lora",
        category: "serif",
        mood: "editorial",
        vn_supported: true,
        fallback: "Georgia, serif",
    },
    FontCatalogEntry {
        name: "Source Serif 4",
        category: "serif",
        mood: "editorial",
        vn_supported: true,
        fallback: "Georgia, serif",
    },
    FontCatalogEntry {
        name: "EB Garamond",
        category: "serif",
        mood: "classic",
        vn_supported: true,
        fallback: "Georgia, serif",
    },
    FontCatalogEntry {
        name: "Cormorant Garamond",
        category: "serif",
        mood: "luxury",
        vn_supported: true,
        fallback: "Georgia, serif",
    },
    FontCatalogEntry {
        name: "Noto Serif",
        category: "serif",
        mood: "editorial",
        vn_supported: true,
        fallback: "Georgia, serif",
    },
    FontCatalogEntry {
        name: "IBM Plex Serif",
        category: "serif",
        mood: "corporate",
        vn_supported: true,
        fallback: "Georgia, serif",
    },
    FontCatalogEntry {
        name: "Libre Baskerville",
        category: "serif",
        mood: "classic",
        vn_supported: false,
        fallback: "Georgia, serif",
    },
    FontCatalogEntry {
        name: "Newsreader",
        category: "serif",
        mood: "editorial",
        vn_supported: true,
        fallback: "Georgia, serif",
    },
    FontCatalogEntry {
        name: "Georgia",
        category: "serif",
        mood: "classic",
        vn_supported: true,
        fallback: "serif",
    },
    FontCatalogEntry {
        name: "Times New Roman",
        category: "serif",
        mood: "formal",
        vn_supported: true,
        fallback: "serif",
    },
    // Sans-serif (VN-supported)
    FontCatalogEntry {
        name: "Be Vietnam Pro",
        category: "sans-serif",
        mood: "modern",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Inter",
        category: "sans-serif",
        mood: "modern",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Plus Jakarta Sans",
        category: "sans-serif",
        mood: "modern",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Manrope",
        category: "sans-serif",
        mood: "minimal",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "DM Sans",
        category: "sans-serif",
        mood: "minimal",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Work Sans",
        category: "sans-serif",
        mood: "modern",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Source Sans 3",
        category: "sans-serif",
        mood: "corporate",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "IBM Plex Sans",
        category: "sans-serif",
        mood: "corporate",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Nunito",
        category: "sans-serif",
        mood: "friendly",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Quicksand",
        category: "sans-serif",
        mood: "friendly",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Montserrat",
        category: "sans-serif",
        mood: "modern",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Poppins",
        category: "sans-serif",
        mood: "friendly",
        vn_supported: false,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Roboto",
        category: "sans-serif",
        mood: "modern",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Open Sans",
        category: "sans-serif",
        mood: "editorial",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Lexend",
        category: "sans-serif",
        mood: "friendly",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Noto Sans",
        category: "sans-serif",
        mood: "corporate",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    FontCatalogEntry {
        name: "Archivo",
        category: "sans-serif",
        mood: "bold",
        vn_supported: true,
        fallback: "system-ui, sans-serif",
    },
    // Display
    FontCatalogEntry {
        name: "Space Grotesk",
        category: "display",
        mood: "tech",
        vn_supported: true,
        fallback: "sans-serif",
    },
    FontCatalogEntry {
        name: "Syne",
        category: "display",
        mood: "bold",
        vn_supported: false,
        fallback: "sans-serif",
    },
    FontCatalogEntry {
        name: "Oswald",
        category: "display",
        mood: "bold",
        vn_supported: true,
        fallback: "sans-serif",
    },
    FontCatalogEntry {
        name: "Anton",
        category: "display",
        mood: "bold",
        vn_supported: true,
        fallback: "sans-serif",
    },
    // Monospace
    FontCatalogEntry {
        name: "JetBrains Mono",
        category: "monospace",
        mood: "tech",
        vn_supported: true,
        fallback: "monospace",
    },
    FontCatalogEntry {
        name: "Fira Code",
        category: "monospace",
        mood: "tech",
        vn_supported: true,
        fallback: "monospace",
    },
    FontCatalogEntry {
        name: "IBM Plex Mono",
        category: "monospace",
        mood: "tech",
        vn_supported: true,
        fallback: "monospace",
    },
    FontCatalogEntry {
        name: "Noto Sans Mono",
        category: "monospace",
        mood: "tech",
        vn_supported: true,
        fallback: "monospace",
    },
];

pub fn run_font_pairing(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let has_file = ["file_base64", "data_uri", "base64", "path", "file"]
        .iter()
        .any(|k| input.get(*k).and_then(Value::as_str).is_some());
    let (family, styles, vn_ok) = if has_file {
        let font_bytes = bytes(input, opts)?;
        let face = ttf_parser::Face::parse(&font_bytes, 0)
            .map_err(|e| ToolError::field("file", format!("invalid font: {e}")))?;
        let family = face
            .names()
            .into_iter()
            .find(|n| n.name_id == ttf_parser::name_id::FAMILY)
            .and_then(|n| n.to_string())
            .unwrap_or_else(|| "Unknown".to_owned());
        let mut styles = Vec::new();
        for i in 0..face.names().len() {
            if let Some(n) = face.names().get(i).and_then(|n| n.to_string()) {
                if !styles.contains(&n) {
                    styles.push(n);
                }
            }
        }
        let (_, _, missing) = check_vietnamese_coverage(&face);
        (family, styles, Some(missing.is_empty()))
    } else {
        let family = str_field(input, &["family", "font", "heading", "text"])
            .unwrap_or("Be Vietnam Pro")
            .to_owned();
        let style = str_field(input, &["style", "category", "mood"])
            .unwrap_or("modern")
            .to_owned();
        (family, vec![style], None)
    };

    let lower = family.to_ascii_lowercase();
    let matched_cat = FONT_CATALOG
        .iter()
        .find(|e| lower.contains(&e.name.to_ascii_lowercase()))
        .map(|e| e.category)
        .unwrap_or_else(|| {
            if lower.contains("mono") || lower.contains("code") || lower.contains("console") {
                "monospace"
            } else if (lower.contains("serif") && !lower.contains("sans"))
                || lower.contains("garamond")
                || lower.contains("baskerville")
                || lower.contains("playfair")
                || lower.contains("georgia")
                || lower.contains("times")
                || lower.contains("lora")
                || lower.contains("merriweather")
            {
                "serif"
            } else if lower.contains("grotesk")
                || lower.contains("display")
                || lower.contains("oswald")
            {
                "display"
            } else {
                "sans-serif"
            }
        });

    let vn_only = bool_or(input, "vietnamese_only", true);
    let target_cat = match matched_cat {
        "serif" | "display" | "monospace" => "sans-serif",
        _ => "serif",
    };

    let candidates: Vec<&FontCatalogEntry> = FONT_CATALOG
        .iter()
        .filter(|e| e.category == target_cat && (!vn_only || e.vn_supported))
        .filter(|e| !lower.contains(&e.name.to_ascii_lowercase()))
        .take(5)
        .collect();

    let pairings: Vec<String> = candidates
        .iter()
        .map(|c| format!("{family} + {}", c.name))
        .collect();
    let body_pick = candidates.first().map_or("Be Vietnam Pro", |c| c.name);
    let body_fb = candidates
        .first()
        .map_or("system-ui, sans-serif", |c| c.fallback);
    let heading_fb = if matched_cat == "serif" {
        "Georgia, serif"
    } else {
        "system-ui, sans-serif"
    };
    let css = format!(
        ":root {{\n  --font-heading: '{family}', {heading_fb};\n  --font-body: '{body_pick}', {body_fb};\n}}\nh1, h2, h3 {{ font-family: var(--font-heading); line-height: 1.2; }}\nbody {{ font-family: var(--font-body); line-height: 1.6; }}"
    );

    Ok(ToolOutput::json(json!({
        "family": family,
        "category": matched_cat,
        "vietnamese_supported": vn_ok,
        "pairings": pairings,
        "recommendations": candidates.iter().map(|c| json!({
            "heading": family,
            "body": c.name,
            "body_category": c.category,
            "mood": c.mood,
            "vietnamese_supported": c.vn_supported
        })).collect::<Vec<_>>(),
        "catalog_size": FONT_CATALOG.len(),
        "css": css,
        "styles": styles
    })))
}
