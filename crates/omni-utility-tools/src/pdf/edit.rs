//! PDF editing, annotation, signing, redaction, and stamping tools:
//! `chinh-sua-pdf`, `chu-thich-pdf`, `ky-ten-pdf`, `che-thong-tin-pdf`,
//! `danh-so-trang-pdf`, `dau-trang-chan-trang-pdf`, `danh-so-bates-pdf`,
//! `dong-dau-ngay-pdf`, `chen-watermark-pdf`.

use crate::common::*;
use lopdf::{Document, Object, ObjectId};
use omni_utility_core::{
    effective_now_utc, Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput,
};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::{
    create::embed_dynamic_image,
    crypto::add_xobjects_to_page,
    deref_dict, effective_box,
    font::{
        attach_font_to_page, decode_pdf_bytes_with_spans, ensure_ext_gstate, extract_text,
        page_font_cmaps, pick_unused_font_name, PdfFontContext, TextAlign, TextStyle,
    },
    load_doc, merged_page_resources, name_opt, op_float, page_numbers, parse_hex_color, save,
};

type RedactBox = (f32, f32, f32, f32);

static RE_EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}").expect("email regex")
});
static RE_PHONE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:\+84|84|0)(?:3|5|7|8|9|2\d)[0-9.\-\s]{7,11}\d").expect("phone regex")
});
static RE_CCCD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\d{12}\b|\b0\d{8}\b").expect("cccd regex"));
static RE_CARD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:\d[ \-]*?){13,16}\b").expect("card regex"));

fn resolve_target_pages(doc: &Document, input: &Value, default_all: bool) -> Result<Vec<u32>> {
    if input.get("pages").is_some() || input.get("range").is_some() {
        return page_numbers(input);
    }
    if let Some(p) = input.get("page").and_then(Value::as_u64) {
        return Ok(vec![p as u32]);
    }
    if default_all {
        Ok(doc.get_pages().keys().copied().collect())
    } else {
        Ok(vec![1])
    }
}

struct PageEditBuffer {
    ops: String,
    font_name_sans: String,
    font_name_mono: String,
    used_sans: bool,
    used_mono: bool,
    ext_gs: HashMap<String, f32>,
    xobjects: Vec<(String, ObjectId)>,
}

impl PageEditBuffer {
    fn new(doc: &Document, page_id: ObjectId) -> Self {
        Self {
            ops: String::from("\n"),
            font_name_sans: pick_unused_font_name(doc, page_id, "FOmniS"),
            font_name_mono: pick_unused_font_name(doc, page_id, "FOmniM"),
            used_sans: false,
            used_mono: false,
            ext_gs: HashMap::new(),
            xobjects: Vec::new(),
        }
    }

    fn gs_for_opacity(&mut self, opacity: f32) -> Option<String> {
        let a = opacity.clamp(0.01, 1.0);
        if a >= 0.999 {
            return None;
        }
        let code = (a * 100.0).round() as u32;
        let name = format!("GSOmni{code}");
        self.ext_gs.entry(name.clone()).or_insert(a);
        Some(name)
    }

    fn flush_to_doc(
        self,
        doc: &mut Document,
        page_id: ObjectId,
        sans_id: Option<ObjectId>,
        mono_id: Option<ObjectId>,
    ) -> Result<()> {
        if self.ops.trim().is_empty() {
            return Ok(());
        }
        if self.used_sans {
            if let Some(fid) = sans_id {
                attach_font_to_page(doc, page_id, &self.font_name_sans, fid);
            }
        }
        if self.used_mono {
            if let Some(fid) = mono_id {
                attach_font_to_page(doc, page_id, &self.font_name_mono, fid);
            }
        }
        for (gs_name, alpha) in self.ext_gs {
            ensure_ext_gstate(doc, page_id, &gs_name, alpha);
        }
        if !self.xobjects.is_empty() {
            add_xobjects_to_page(doc, page_id, &self.xobjects);
        }
        let mut bytes = self.ops.into_bytes();
        if !bytes.ends_with(b"\n") {
            bytes.push(b'\n');
        }
        doc.add_page_contents(page_id, bytes)
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))
    }
}

pub(crate) fn run_edit(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "chinh-sua-pdf" => run_editor(input, opts),
        "chu-thich-pdf" => run_annotator(input, opts),
        "ky-ten-pdf" => run_signer(input, opts),
        "che-thong-tin-pdf" => run_redact(input, opts),
        "danh-so-trang-pdf"
        | "dau-trang-chan-trang-pdf"
        | "danh-so-bates-pdf"
        | "dong-dau-ngay-pdf"
        | "chen-watermark-pdf" => run_stamps(slug, input, opts),
        _ => Err(ToolError::new(ErrorCode::NotFound, "unknown edit slug")),
    }
}

fn draw_arrow_ops(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: [f32; 3],
    stroke_w: f32,
    gs: Option<&str>,
) -> String {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let ux = dx / len;
    let uy = dy / len;
    let head = (stroke_w * 4.5).clamp(7.0, 18.0);
    let wing = head * 0.48;
    let bx = x2 - ux * head;
    let by = y2 - uy * head;
    let lx = bx - uy * wing;
    let ly = by + ux * wing;
    let rx = bx + uy * wing;
    let ry = by - ux * wing;
    let mut s = String::from("q ");
    if let Some(g) = gs {
        s.push_str(&format!("/{g} gs "));
    }
    s.push_str(&format!(
        "{:.3} {:.3} {:.3} RG {:.3} {:.3} {:.3} rg {stroke_w:.2} w 1 J 1 j \
         {x1:.2} {y1:.2} m {bx:.2} {by:.2} l S \
         {x2:.2} {y2:.2} m {lx:.2} {ly:.2} l {rx:.2} {ry:.2} l f Q\n",
        color[0], color[1], color[2], color[0], color[1], color[2]
    ));
    s
}

fn draw_ellipse_ops(
    rect: [f32; 4],
    stroke: Option<[f32; 3]>,
    fill: Option<[f32; 3]>,
    stroke_w: f32,
    gs: Option<&str>,
) -> String {
    let [x, y, w, h] = rect;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let cx = x + rx;
    let cy = y + ry;
    let k = 0.552_284_8f32;
    let kx = rx * k;
    let ky = ry * k;
    let mut s = String::from("q ");
    if let Some(g) = gs {
        s.push_str(&format!("/{g} gs "));
    }
    if let Some(sc) = stroke {
        s.push_str(&format!(
            "{:.3} {:.3} {:.3} RG {stroke_w:.2} w ",
            sc[0], sc[1], sc[2]
        ));
    }
    if let Some(fc) = fill {
        s.push_str(&format!("{:.3} {:.3} {:.3} rg ", fc[0], fc[1], fc[2]));
    }
    s.push_str(&format!(
        "{:.2} {:.2} m \
         {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c \
         {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c \
         {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c \
         {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c ",
        cx + rx,
        cy,
        cx + rx,
        cy + ky,
        cx + kx,
        cy + ry,
        cx,
        cy + ry,
        cx - kx,
        cy + ry,
        cx - rx,
        cy + ky,
        cx - rx,
        cy,
        cx - rx,
        cy - ky,
        cx - kx,
        cy - ry,
        cx,
        cy - ry,
        cx + kx,
        cy - ry,
        cx + rx,
        cy - ky,
        cx + rx,
        cy,
    ));
    match (fill.is_some(), stroke.is_some()) {
        (true, true) => s.push_str("B Q\n"),
        (true, false) => s.push_str("f Q\n"),
        _ => s.push_str("S Q\n"),
    }
    s
}

fn parse_align(s: Option<&str>) -> TextAlign {
    match s.unwrap_or("left").to_ascii_lowercase().as_str() {
        "center" | "middle" => TextAlign::Center,
        "right" => TextAlign::Right,
        _ => TextAlign::Left,
    }
}

fn run_editor(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (mut doc, _, _) = load_doc(input, opts)?;
    let pages_map = doc.get_pages();
    let default_pages = resolve_target_pages(&doc, input, false)?;

    let edits: Vec<Value> = if let Some(arr) = input
        .get("edits")
        .or_else(|| input.get("operations"))
        .or_else(|| input.get("elements"))
        .and_then(Value::as_array)
    {
        arr.clone()
    } else {
        let mut items = Vec::new();
        if let Some(wo) = input.get("whiteout").filter(|v| v.is_object()) {
            let mut obj = wo.clone();
            if let Some(m) = obj.as_object_mut() {
                m.insert("type".to_owned(), json!("whiteout"));
            }
            items.push(obj);
        }
        if input.get("image_base64").is_some() {
            items.push(json!({
                "type": "image",
                "file_base64": input["image_base64"],
                "x": f64_or(input, "x", 40.0),
                "y": f64_or(input, "y", 60.0),
                "width": f64_or(input, "width", 160.0),
                "height": f64_or(input, "height", 80.0),
                "opacity": f64_or(input, "opacity", 1.0),
                "rotate": f64_or(input, "rotate", 0.0),
            }));
        } else {
            let txt = str_field(input, &["text", "value", "content"]).unwrap_or("Omni Utility");
            items.push(json!({
                "type": str_field(input, &["type", "kind"]).unwrap_or("text"),
                "text": txt,
                "x": f64_or(input, "x", 40.0),
                "y": f64_or(input, "y", 60.0),
                "size": f64_or(input, "size", 14.0),
                "color": str_field(input, &["color"]).unwrap_or("#0f172a"),
                "bold": bool_or(input, "bold", false),
                "italic": bool_or(input, "italic", false),
                "opacity": f64_or(input, "opacity", 1.0),
                "rotate": f64_or(input, "rotate", 0.0),
                "font": str_field(input, &["font"]).unwrap_or("sans"),
                "align": str_field(input, &["align"]).unwrap_or("left"),
            }));
        }
        items
    };

    let mut font_ctx = PdfFontContext::new();
    let mut buffers: HashMap<ObjectId, PageEditBuffer> = HashMap::new();
    let mut edited_pages: HashSet<ObjectId> = HashSet::new();
    let mut img_idx = 0usize;

    for item in &edits {
        let target_pages: Vec<u32> = if item.get("page").is_some() || item.get("pages").is_some() {
            resolve_target_pages(&doc, item, false)?
        } else {
            default_pages.clone()
        };
        let kind = str_field(item, &["type", "kind", "op"])
            .unwrap_or("text")
            .to_ascii_lowercase();
        let opacity = f64_or(item, "opacity", 1.0).clamp(0.01, 1.0) as f32;

        for pn in target_pages {
            let Some(&pid) = pages_map.get(&pn) else {
                continue;
            };
            edited_pages.insert(pid);
            let buf = buffers
                .entry(pid)
                .or_insert_with(|| PageEditBuffer::new(&doc, pid));
            let gs = buf.gs_for_opacity(opacity);

            match kind.as_str() {
                "whiteout" | "erase" | "rect" | "box" => {
                    let x = f64_or(item, "x", 40.0) as f32;
                    let y = f64_or(item, "y", 40.0) as f32;
                    let w = f64_or(item, "width", 140.0).max(1.0) as f32;
                    let h = f64_or(item, "height", 24.0).max(1.0) as f32;
                    let default_fill = if matches!(kind.as_str(), "whiteout" | "erase") {
                        Some("#ffffff")
                    } else {
                        None
                    };
                    let fill_hex = str_field(item, &["fill", "background"]).or(default_fill);
                    let default_stroke = if fill_hex.is_none() {
                        Some("#0f172a")
                    } else {
                        None
                    };
                    let stroke_hex = str_field(item, &["stroke", "color"]).or(default_stroke);
                    let sw = f64_or(item, "stroke_width", 1.5).max(0.2) as f32;
                    let mut op = String::from("q ");
                    if let Some(ref g) = gs {
                        op.push_str(&format!("/{g} gs "));
                    }
                    if let Some(fh) = fill_hex {
                        let fc = parse_hex_color(fh, [1.0, 1.0, 1.0]);
                        op.push_str(&format!("{:.3} {:.3} {:.3} rg ", fc[0], fc[1], fc[2]));
                    }
                    if let Some(sh) = stroke_hex {
                        let sc = parse_hex_color(sh, [0.06, 0.09, 0.16]);
                        op.push_str(&format!(
                            "{:.3} {:.3} {:.3} RG {sw:.2} w ",
                            sc[0], sc[1], sc[2]
                        ));
                    }
                    let cmd = match (fill_hex.is_some(), stroke_hex.is_some()) {
                        (true, true) => "B",
                        (true, false) => "f",
                        _ => "S",
                    };
                    op.push_str(&format!("{x:.2} {y:.2} {w:.2} {h:.2} re {cmd} Q\n"));
                    buf.ops.push_str(&op);
                }
                "highlight" => {
                    let x = f64_or(item, "x", 40.0) as f32;
                    let y = f64_or(item, "y", 60.0) as f32;
                    let w = f64_or(item, "width", 160.0).max(1.0) as f32;
                    let h = f64_or(item, "height", 16.0).max(1.0) as f32;
                    let hl_op = f64_or(item, "opacity", 0.35).clamp(0.05, 0.9) as f32;
                    let hl_gs = buf.gs_for_opacity(hl_op);
                    let c = parse_hex_color(
                        str_field(item, &["color"]).unwrap_or("#fde047"),
                        [0.99, 0.88, 0.28],
                    );
                    buf.ops.push_str("q ");
                    if let Some(ref g) = hl_gs {
                        buf.ops.push_str(&format!("/{g} gs "));
                    }
                    buf.ops.push_str(&format!(
                        "{:.3} {:.3} {:.3} rg {x:.2} {y:.2} {w:.2} {h:.2} re f Q\n",
                        c[0], c[1], c[2]
                    ));
                }
                "line" | "arrow" => {
                    let x1 = f64_or(item, "x1", f64_or(item, "x", 40.0)) as f32;
                    let y1 = f64_or(item, "y1", f64_or(item, "y", 60.0)) as f32;
                    let x2 = f64_or(item, "x2", f64::from(x1) + 120.0) as f32;
                    let y2 = f64_or(item, "y2", f64::from(y1)) as f32;
                    let sw = f64_or(item, "stroke_width", 1.8).max(0.3) as f32;
                    let c = parse_hex_color(
                        str_field(item, &["color"]).unwrap_or("#dc2626"),
                        [0.86, 0.15, 0.15],
                    );
                    if kind == "arrow" || bool_or(item, "arrow", false) {
                        buf.ops
                            .push_str(&draw_arrow_ops(x1, y1, x2, y2, c, sw, gs.as_deref()));
                    } else {
                        buf.ops.push_str("q ");
                        if let Some(ref g) = gs {
                            buf.ops.push_str(&format!("/{g} gs "));
                        }
                        buf.ops.push_str(&format!(
                            "{:.3} {:.3} {:.3} RG {sw:.2} w 1 J {x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S Q\n",
                            c[0], c[1], c[2]
                        ));
                    }
                }
                "circle" | "ellipse" => {
                    let x = f64_or(item, "x", 40.0) as f32;
                    let y = f64_or(item, "y", 60.0) as f32;
                    let w = f64_or(item, "width", 80.0).max(1.0) as f32;
                    let h = f64_or(item, "height", f64::from(w)).max(1.0) as f32;
                    let sw = f64_or(item, "stroke_width", 1.5).max(0.3) as f32;
                    let stroke = str_field(item, &["stroke", "color"])
                        .map(|h| parse_hex_color(h, [0.1, 0.1, 0.1]))
                        .or(Some([0.1, 0.1, 0.1]));
                    let fill =
                        str_field(item, &["fill"]).map(|h| parse_hex_color(h, [1.0, 1.0, 1.0]));
                    buf.ops.push_str(&draw_ellipse_ops(
                        [x, y, w, h],
                        stroke,
                        fill,
                        sw,
                        gs.as_deref(),
                    ));
                }
                "image" => {
                    if let Ok(img_bytes) = bytes(item, opts) {
                        if let Ok(img) = ::image::load_from_memory(&img_bytes) {
                            let img_id = embed_dynamic_image(&mut doc, &img, 90)?;
                            let x = f64_or(item, "x", 40.0) as f32;
                            let y = f64_or(item, "y", 60.0) as f32;
                            let iw = img.width().max(1) as f32;
                            let ih = img.height().max(1) as f32;
                            let target_w = item
                                .get("width")
                                .and_then(Value::as_f64)
                                .map(|v| v.max(1.0) as f32);
                            let target_h = item
                                .get("height")
                                .and_then(Value::as_f64)
                                .map(|v| v.max(1.0) as f32);
                            let (dw, dh) = match (target_w, target_h) {
                                (Some(w), Some(h)) => (w, h),
                                (Some(w), None) => (w, w * ih / iw),
                                (None, Some(h)) => (h * iw / ih, h),
                                (None, None) => (iw.min(200.0), (iw.min(200.0)) * ih / iw),
                            };
                            let rot = f64_or(item, "rotate", 0.0) as f32;
                            let xname = format!("EdImg{img_idx}");
                            img_idx += 1;
                            buf.xobjects.push((xname.clone(), img_id));
                            let mut op = String::from("q ");
                            if let Some(ref g) = gs {
                                op.push_str(&format!("/{g} gs "));
                            }
                            if rot.abs() > 0.01 {
                                let rad = rot.to_radians();
                                let (cos, sin) = (rad.cos(), rad.sin());
                                let cx = x + dw * 0.5;
                                let cy = y + dh * 0.5;
                                op.push_str(&format!(
                                    "1 0 0 1 {cx:.2} {cy:.2} cm {cos:.5} {sin:.5} {:.5} {cos:.5} 0 0 cm \
                                     {dw:.2} 0 0 {dh:.2} {:.2} {:.2} cm /{xname} Do Q\n",
                                    -sin,
                                    -dw * 0.5,
                                    -dh * 0.5
                                ));
                            } else {
                                op.push_str(&format!(
                                    "{dw:.2} 0 0 {dh:.2} {x:.2} {y:.2} cm /{xname} Do Q\n"
                                ));
                            }
                            buf.ops.push_str(&op);
                        }
                    }
                }
                _ => {
                    let txt = str_field(item, &["text", "value", "content"]).unwrap_or("");
                    if txt.is_empty() {
                        continue;
                    }
                    let x = f64_or(item, "x", 40.0) as f32;
                    let mut y = f64_or(item, "y", 60.0) as f32;
                    let size = f64_or(item, "size", 14.0).clamp(4.0, 200.0) as f32;
                    let mono =
                        str_field(item, &["font"]).is_some_and(|f| f.eq_ignore_ascii_case("mono"));
                    let align = parse_align(str_field(item, &["align"]));
                    let rot = f64_or(item, "rotate", 0.0) as f32;
                    let style = TextStyle {
                        size,
                        color: parse_hex_color(
                            str_field(item, &["color"]).unwrap_or("#0f172a"),
                            [0.06, 0.09, 0.16],
                        ),
                        bold: bool_or(item, "bold", false),
                        italic: bool_or(item, "italic", false),
                        underline: bool_or(item, "underline", false),
                        strikeout: bool_or(item, "strikeout", false),
                        mono,
                    };
                    let font_res = if mono {
                        buf.used_mono = true;
                        buf.font_name_mono.clone()
                    } else {
                        buf.used_sans = true;
                        buf.font_name_sans.clone()
                    };
                    let lines = if let Some(mw) = item.get("max_width").and_then(Value::as_f64) {
                        font_ctx.wrap_text(txt, mw.max(20.0) as f32, size, mono, false)
                    } else {
                        txt.split('\n').map(ToOwned::to_owned).collect()
                    };
                    let step = size * 1.35;
                    for line in lines {
                        if !line.is_empty() {
                            let ops = font_ctx.draw_text_ops_with_gs(
                                &font_res,
                                gs.as_deref(),
                                &line,
                                x,
                                y,
                                &style,
                                align,
                                rot,
                            );
                            buf.ops.push_str(&ops);
                        }
                        y -= step;
                    }
                }
            }
        }
    }

    let sans_id = if font_ctx.has_sans() {
        Some(font_ctx.embed_sans(&mut doc)?)
    } else {
        None
    };
    let mono_id = if font_ctx.has_mono() {
        Some(font_ctx.embed_mono(&mut doc)?)
    } else {
        None
    };
    for (pid, buf) in buffers {
        buf.flush_to_doc(&mut doc, pid, sans_id, mono_id)?;
    }

    let bytes = save(&mut doc)?;
    Ok(ToolOutput {
        result: json!({"edited": edited_pages.len(), "operations": edits.len()}),
        artifacts: vec![Artifact::new("edited.pdf", "application/pdf", bytes)],
        warnings: vec![],
    })
}

fn run_annotator(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (mut doc, _, _) = load_doc(input, opts)?;
    let pages_map = doc.get_pages();
    let default_pages = resolve_target_pages(&doc, input, false)?;

    let annotations: Vec<Value> = if let Some(arr) = input
        .get("annotations")
        .or_else(|| input.get("items"))
        .and_then(Value::as_array)
    {
        arr.clone()
    } else {
        let kind = str_field(input, &["type", "kind"]).unwrap_or_else(|| {
            if input.get("points").is_some() || input.get("paths").is_some() {
                "ink"
            } else if input.get("note").is_some() {
                "note"
            } else if input.get("text").is_some() || input.get("annotation").is_some() {
                "callout"
            } else {
                "highlight"
            }
        });
        vec![json!({
            "type": kind,
            "text": str_field(input, &["text", "annotation", "note"]).unwrap_or("Ghi chú"),
            "x": f64_or(input, "x", 40.0),
            "y": f64_or(input, "y", 60.0),
            "width": f64_or(input, "width", 180.0),
            "height": f64_or(input, "height", 24.0),
            "x2": input.get("x2").cloned().unwrap_or(Value::Null),
            "y2": input.get("y2").cloned().unwrap_or(Value::Null),
            "color": str_field(input, &["color"]).unwrap_or(if kind == "highlight" { "#facc15" } else { "#dc2626" }),
            "opacity": f64_or(input, "opacity", if kind == "highlight" { 0.35 } else { 1.0 }),
            "stroke_width": f64_or(input, "stroke_width", 2.0),
            "points": input.get("points").cloned().unwrap_or(Value::Null),
            "paths": input.get("paths").cloned().unwrap_or(Value::Null),
            "size": f64_or(input, "size", 11.0),
        })]
    };

    let mut font_ctx = PdfFontContext::new();
    let mut buffers: HashMap<ObjectId, PageEditBuffer> = HashMap::new();
    let mut annotated_pages: HashSet<ObjectId> = HashSet::new();
    let mut added = 0usize;

    for item in &annotations {
        let target_pages = if item.get("page").is_some() || item.get("pages").is_some() {
            resolve_target_pages(&doc, item, false)?
        } else {
            default_pages.clone()
        };
        let kind = str_field(item, &["type", "kind"])
            .unwrap_or("highlight")
            .to_ascii_lowercase();
        let default_color = match kind.as_str() {
            "highlight" => "#fde047",
            "note" | "sticky" => "#fef08a",
            "underline" => "#2563eb",
            _ => "#dc2626",
        };
        let color = parse_hex_color(
            str_field(item, &["color"]).unwrap_or(default_color),
            [0.98, 0.85, 0.25],
        );
        let default_op = if kind == "highlight" { 0.35 } else { 1.0 };
        let opacity = f64_or(item, "opacity", default_op).clamp(0.05, 1.0) as f32;
        let sw = f64_or(item, "stroke_width", 2.0).max(0.3) as f32;

        for pn in target_pages {
            let Some(&pid) = pages_map.get(&pn) else {
                continue;
            };
            annotated_pages.insert(pid);
            let buf = buffers
                .entry(pid)
                .or_insert_with(|| PageEditBuffer::new(&doc, pid));
            let gs = buf.gs_for_opacity(opacity);

            match kind.as_str() {
                "highlight" => {
                    let x = f64_or(item, "x", 40.0) as f32;
                    let y = f64_or(item, "y", 60.0) as f32;
                    let w = f64_or(item, "width", 180.0).max(1.0) as f32;
                    let h = f64_or(item, "height", 16.0).max(1.0) as f32;
                    buf.ops.push_str("q ");
                    if let Some(ref g) = gs {
                        buf.ops.push_str(&format!("/{g} gs "));
                    }
                    buf.ops.push_str(&format!(
                        "{:.3} {:.3} {:.3} rg {x:.2} {y:.2} {w:.2} {h:.2} re f Q\n",
                        color[0], color[1], color[2]
                    ));
                    added += 1;
                }
                "underline" | "strikeout" => {
                    let x = f64_or(item, "x", 40.0) as f32;
                    let y = f64_or(item, "y", 60.0) as f32;
                    let w = f64_or(item, "width", 160.0).max(1.0) as f32;
                    let ly = if kind == "strikeout" { y + 5.0 } else { y };
                    buf.ops.push_str("q ");
                    if let Some(ref g) = gs {
                        buf.ops.push_str(&format!("/{g} gs "));
                    }
                    buf.ops.push_str(&format!(
                        "{:.3} {:.3} {:.3} RG {sw:.2} w {x:.2} {ly:.2} m {:.2} {ly:.2} l S Q\n",
                        color[0],
                        color[1],
                        color[2],
                        x + w
                    ));
                    added += 1;
                }
                "ink" | "freehand" | "pen" | "draw" => {
                    let mut all_paths: Vec<Vec<(f32, f32)>> = Vec::new();
                    if let Some(pts) = item.get("points").and_then(Value::as_array) {
                        all_paths.push(parse_point_list(pts));
                    }
                    if let Some(paths) = item.get("paths").and_then(Value::as_array) {
                        for p in paths {
                            if let Some(arr) = p.as_array() {
                                all_paths.push(parse_point_list(arr));
                            }
                        }
                    }
                    for path in all_paths {
                        if path.len() >= 2 {
                            buf.ops.push_str("q ");
                            if let Some(ref g) = gs {
                                buf.ops.push_str(&format!("/{g} gs "));
                            }
                            buf.ops.push_str(&format!(
                                "{:.3} {:.3} {:.3} RG {sw:.2} w 1 J 1 j {:.2} {:.2} m ",
                                color[0], color[1], color[2], path[0].0, path[0].1
                            ));
                            for &(px, py) in &path[1..] {
                                buf.ops.push_str(&format!("{px:.2} {py:.2} l "));
                            }
                            buf.ops.push_str("S Q\n");
                            added += 1;
                        }
                    }
                }
                "arrow" | "line" => {
                    let x1 = f64_or(item, "x1", f64_or(item, "x", 40.0)) as f32;
                    let y1 = f64_or(item, "y1", f64_or(item, "y", 60.0)) as f32;
                    let x2 = f64_or(item, "x2", f64::from(x1) + 110.0) as f32;
                    let y2 = f64_or(item, "y2", f64::from(y1) + 40.0) as f32;
                    if kind == "arrow" {
                        buf.ops
                            .push_str(&draw_arrow_ops(x1, y1, x2, y2, color, sw, gs.as_deref()));
                    } else {
                        buf.ops.push_str(&format!(
                            "q {:.3} {:.3} {:.3} RG {sw:.2} w 1 J {x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S Q\n",
                            color[0], color[1], color[2]
                        ));
                    }
                    added += 1;
                }
                "rect" | "box" => {
                    let x = f64_or(item, "x", 40.0) as f32;
                    let y = f64_or(item, "y", 60.0) as f32;
                    let w = f64_or(item, "width", 140.0).max(1.0) as f32;
                    let h = f64_or(item, "height", 50.0).max(1.0) as f32;
                    buf.ops.push_str("q ");
                    if let Some(ref g) = gs {
                        buf.ops.push_str(&format!("/{g} gs "));
                    }
                    if let Some(fill_hex) = str_field(item, &["fill"]) {
                        let fc = parse_hex_color(fill_hex, [1.0, 1.0, 0.8]);
                        buf.ops.push_str(&format!(
                            "{:.3} {:.3} {:.3} rg {:.3} {:.3} {:.3} RG {sw:.2} w {x:.2} {y:.2} {w:.2} {h:.2} re B Q\n",
                            fc[0], fc[1], fc[2], color[0], color[1], color[2]
                        ));
                    } else {
                        buf.ops.push_str(&format!(
                            "{:.3} {:.3} {:.3} RG {sw:.2} w {x:.2} {y:.2} {w:.2} {h:.2} re S Q\n",
                            color[0], color[1], color[2]
                        ));
                    }
                    added += 1;
                }
                "circle" | "ellipse" => {
                    let x = f64_or(item, "x", 40.0) as f32;
                    let y = f64_or(item, "y", 60.0) as f32;
                    let w = f64_or(item, "width", 80.0).max(1.0) as f32;
                    let h = f64_or(item, "height", f64::from(w)).max(1.0) as f32;
                    buf.ops.push_str(&draw_ellipse_ops(
                        [x, y, w, h],
                        Some(color),
                        None,
                        sw,
                        gs.as_deref(),
                    ));
                    added += 1;
                }
                _ => {
                    // Sticky note / callout with Unicode NotoSans box!
                    let txt = str_field(item, &["text", "note", "annotation"]).unwrap_or("Ghi chú");
                    let x = f64_or(item, "x", 40.0) as f32;
                    let y = f64_or(item, "y", 60.0) as f32;
                    let size = f64_or(item, "size", 11.0).clamp(7.0, 36.0) as f32;
                    let max_w = f64_or(item, "width", 220.0).max(60.0) as f32;
                    let pad = 6.0f32;
                    let lines = font_ctx.wrap_text(txt, max_w - pad * 2.0, size, false, false);
                    let step = size * 1.32;
                    let box_h = (lines.len().max(1) as f32 * step) + pad * 2.0;
                    let bg = if kind == "note" || kind == "sticky" {
                        color
                    } else {
                        [0.99, 0.98, 0.90]
                    };
                    let border = [0.85, 0.65, 0.12];
                    buf.ops.push_str("q ");
                    if let Some(ref g) = gs {
                        buf.ops.push_str(&format!("/{g} gs "));
                    }
                    buf.ops.push_str(&format!(
                        "{:.3} {:.3} {:.3} rg {:.3} {:.3} {:.3} RG 0.8 w {x:.2} {y:.2} {max_w:.2} {box_h:.2} re B Q\n",
                        bg[0], bg[1], bg[2], border[0], border[1], border[2]
                    ));
                    buf.used_sans = true;
                    let font_res = buf.font_name_sans.clone();
                    let style = TextStyle {
                        size,
                        color: [0.08, 0.10, 0.14],
                        ..TextStyle::default()
                    };
                    let mut ly = y + box_h - pad - size * 0.85;
                    for line in lines {
                        if !line.is_empty() {
                            let tops = font_ctx.draw_text_ops_with_gs(
                                &font_res,
                                gs.as_deref(),
                                &line,
                                x + pad,
                                ly,
                                &style,
                                TextAlign::Left,
                                0.0,
                            );
                            buf.ops.push_str(&tops);
                        }
                        ly -= step;
                    }
                    added += 1;
                }
            }
        }
    }

    let sans_id = if font_ctx.has_sans() {
        Some(font_ctx.embed_sans(&mut doc)?)
    } else {
        None
    };
    for (pid, buf) in buffers {
        buf.flush_to_doc(&mut doc, pid, sans_id, None)?;
    }

    let bytes = save(&mut doc)?;
    Ok(ToolOutput {
        result: json!({
            "annotated": annotated_pages.len(),
            "edited": annotated_pages.len(),
            "annotations_added": added
        }),
        artifacts: vec![Artifact::new("annotated.pdf", "application/pdf", bytes)],
        warnings: vec![],
    })
}

fn parse_point_list(arr: &[Value]) -> Vec<(f32, f32)> {
    arr.iter()
        .filter_map(|p| {
            if let Some(pair) = p.as_array() {
                if pair.len() >= 2 {
                    return Some((pair[0].as_f64()? as f32, pair[1].as_f64()? as f32));
                }
            } else if let Some(obj) = p.as_object() {
                return Some((
                    obj.get("x")?.as_f64()? as f32,
                    obj.get("y")?.as_f64()? as f32,
                ));
            }
            None
        })
        .collect()
}

fn run_signer(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (mut doc, _, _) = load_doc(input, opts)?;
    let pages_map = doc.get_pages();
    let default_pages = resolve_target_pages(&doc, input, false)?;
    let now_str = effective_now_utc(opts).format("%Y-%m-%d").to_string();

    let placements: Vec<Value> = if let Some(arr) = input
        .get("placements")
        .or_else(|| input.get("signatures"))
        .and_then(Value::as_array)
    {
        arr.clone()
    } else {
        vec![input.clone()]
    };

    let mut font_ctx = PdfFontContext::new();
    let mut buffers: HashMap<ObjectId, PageEditBuffer> = HashMap::new();
    let mut signed_pages: HashSet<ObjectId> = HashSet::new();
    let mut mode_used = "typed";
    let mut sig_img_idx = 0usize;

    for item in &placements {
        let target_pages = if item.get("page").is_some() || item.get("pages").is_some() {
            resolve_target_pages(&doc, item, false)?
        } else {
            default_pages.clone()
        };
        let x = f64_or(item, "x", 60.0) as f32;
        let y = f64_or(item, "y", 72.0) as f32;
        let box_w = f64_or(item, "width", 180.0).max(20.0) as f32;
        let box_h = f64_or(item, "height", 64.0).max(16.0) as f32;
        let opacity = f64_or(item, "opacity", 1.0).clamp(0.05, 1.0) as f32;
        let color = parse_hex_color(
            str_field(item, &["color"]).unwrap_or("#1e3a8a"),
            [0.12, 0.23, 0.54],
        );

        let sig_img_b64 = str_field(
            item,
            &["signature_image", "image_base64", "signature_base64"],
        );
        let strokes = item
            .get("strokes")
            .or_else(|| item.get("paths"))
            .and_then(Value::as_array)
            .cloned();

        let include_date =
            bool_or(item, "include_date", false) || item.get("signed_date").is_some();
        let date_text = str_field(item, &["signed_date", "date"]).unwrap_or(&now_str);
        let label = str_field(item, &["signed_by", "label", "name"]);

        for pn in target_pages {
            let Some(&pid) = pages_map.get(&pn) else {
                continue;
            };
            signed_pages.insert(pid);
            let buf = buffers
                .entry(pid)
                .or_insert_with(|| PageEditBuffer::new(&doc, pid));
            let gs = buf.gs_for_opacity(opacity);

            let mut cur_y = y;
            if let Some(b64_img) = sig_img_b64 {
                mode_used = "image";
                if let Ok(raw) = decode_base64(b64_img) {
                    if let Ok(img) = ::image::load_from_memory(&raw) {
                        let img_id = embed_dynamic_image(&mut doc, &img, 92)?;
                        let iw = img.width().max(1) as f32;
                        let ih = img.height().max(1) as f32;
                        let s = (box_w / iw).min(box_h / ih);
                        let dw = iw * s;
                        let dh = ih * s;
                        let xname = format!("SigImg{sig_img_idx}");
                        sig_img_idx += 1;
                        buf.xobjects.push((xname.clone(), img_id));
                        buf.ops.push_str("q ");
                        if let Some(ref g) = gs {
                            buf.ops.push_str(&format!("/{g} gs "));
                        }
                        buf.ops.push_str(&format!(
                            "{dw:.2} 0 0 {dh:.2} {x:.2} {y:.2} cm /{xname} Do Q\n"
                        ));
                    }
                }
            } else if let Some(ref stroke_arr) = strokes {
                mode_used = "drawn";
                let sw = f64_or(item, "stroke_width", 2.0).max(0.4) as f32;
                let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();
                for s_val in stroke_arr {
                    if let Some(arr) = s_val.as_array() {
                        paths.push(parse_point_list(arr));
                    }
                }
                // Check if coordinates are normalized 0..1 or relative to box vs page coords.
                let max_coord = paths
                    .iter()
                    .flatten()
                    .fold(0.0f32, |m, &(px, py)| m.max(px.abs()).max(py.abs()));
                let normalized = max_coord <= 1.01;
                for path in paths {
                    if path.len() >= 2 {
                        buf.ops.push_str("q ");
                        if let Some(ref g) = gs {
                            buf.ops.push_str(&format!("/{g} gs "));
                        }
                        buf.ops.push_str(&format!(
                            "{:.3} {:.3} {:.3} RG {sw:.2} w 1 J 1 j ",
                            color[0], color[1], color[2]
                        ));
                        for (idx, &(px, py)) in path.iter().enumerate() {
                            let (ax, ay) = if normalized {
                                (x + px * box_w, y + (1.0 - py) * box_h)
                            } else {
                                (px, py)
                            };
                            let cmd = if idx == 0 { "m" } else { "l" };
                            buf.ops.push_str(&format!("{ax:.2} {ay:.2} {cmd} "));
                        }
                        buf.ops.push_str("S Q\n");
                    }
                }
            } else {
                mode_used = "typed";
                let sig_text = str_field(item, &["signature", "text"]).unwrap_or("Omni Utility");
                let size = f64_or(item, "size", 18.0).clamp(8.0, 72.0) as f32;
                buf.used_sans = true;
                let font_res = buf.font_name_sans.clone();
                let sig_style = TextStyle {
                    size,
                    color,
                    italic: true,
                    bold: true,
                    ..TextStyle::default()
                };
                let sig_y = y + if include_date || label.is_some() {
                    14.0
                } else {
                    4.0
                };
                let ops = font_ctx.draw_text_ops_with_gs(
                    &font_res,
                    gs.as_deref(),
                    sig_text,
                    x,
                    sig_y,
                    &sig_style,
                    TextAlign::Left,
                    0.0,
                );
                buf.ops.push_str(&ops);
                let line_w = font_ctx.measure_pt(sig_text, size, false).max(60.0);
                buf.ops.push_str(&format!(
                    "q {:.3} {:.3} {:.3} RG 0.7 w {x:.2} {:.2} m {:.2} {:.2} l S Q\n",
                    color[0],
                    color[1],
                    color[2],
                    sig_y - 3.0,
                    x + line_w + 8.0,
                    sig_y - 3.0
                ));
                cur_y = sig_y - 14.0;
            }

            if include_date || label.is_some() {
                buf.used_sans = true;
                let font_res = buf.font_name_sans.clone();
                let mut sub_parts = Vec::new();
                if let Some(l) = label {
                    sub_parts.push(l.to_owned());
                }
                if include_date {
                    sub_parts.push(format!("Ngày ký: {date_text}"));
                }
                let sub = sub_parts.join(" · ");
                let sub_style = TextStyle {
                    size: 8.5,
                    color: [0.28, 0.34, 0.42],
                    ..TextStyle::default()
                };
                let sub_ops = font_ctx.draw_text_ops_with_gs(
                    &font_res,
                    gs.as_deref(),
                    &sub,
                    x,
                    cur_y.min(y - 2.0),
                    &sub_style,
                    TextAlign::Left,
                    0.0,
                );
                buf.ops.push_str(&sub_ops);
            }
        }
    }

    let sans_id = if font_ctx.has_sans() {
        Some(font_ctx.embed_sans(&mut doc)?)
    } else {
        None
    };
    for (pid, buf) in buffers {
        buf.flush_to_doc(&mut doc, pid, sans_id, None)?;
    }

    let bytes = save(&mut doc)?;
    Ok(ToolOutput {
        result: json!({
            "signed": signed_pages.len(),
            "edited": signed_pages.len(),
            "mode": mode_used
        }),
        artifacts: vec![Artifact::new("signed.pdf", "application/pdf", bytes)],
        warnings: vec![],
    })
}

// =========================================================================
// che-thong-tin-pdf (Security-Critical Content-Stream Redaction + PII + Boxes)
// =========================================================================

fn page_has_form_xobject(doc: &Document, page_id: ObjectId) -> bool {
    let res = merged_page_resources(doc, page_id);
    if let Some(xobjs) = res.get(b"XObject").ok().and_then(|o| deref_dict(doc, o)) {
        for (_, obj) in xobjs.iter() {
            if let Ok(xid) = obj.as_reference() {
                if let Ok(Object::Stream(s)) = doc.get_object(xid) {
                    if s.dict.get(b"Subtype").ok().and_then(name_opt) == Some("Form") {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn collect_pii_matches_on_page(
    doc: &Document,
    page_id: ObjectId,
    pii_kinds: &[String],
) -> Vec<String> {
    let mut found = HashSet::new();
    let Ok(content) = doc.get_and_decode_page_content(page_id) else {
        return Vec::new();
    };
    let cmaps = page_font_cmaps(doc, page_id);
    let mut cur_font: Vec<u8> = Vec::new();
    let mut line_text = String::new();

    let scan_line = |line: &str, found: &mut HashSet<String>| {
        if line.is_empty() {
            return;
        }
        for kind in pii_kinds {
            let re: Option<&Regex> = match kind.as_str() {
                "email" => Some(&*RE_EMAIL),
                "phone" | "sdt" => Some(&*RE_PHONE),
                "cccd" | "cmnd" | "id" => Some(&*RE_CCCD),
                "card" | "credit_card" => Some(&*RE_CARD),
                _ => None,
            };
            if let Some(r) = re {
                for m in r.find_iter(line) {
                    let s = m.as_str().trim();
                    if !s.is_empty() {
                        found.insert(s.to_owned());
                    }
                }
            }
        }
    };

    for op in &content.operations {
        match op.operator.as_str() {
            "Tf" => {
                if let Some(name) = op.operands.first().and_then(|o| o.as_name().ok()) {
                    cur_font = name.to_vec();
                }
            }
            "Tj" | "'" | "\"" => {
                let idx = if op.operator == "\"" { 2 } else { 0 };
                if let Some(Object::String(raw, _)) = op.operands.get(idx) {
                    let (s, _) = decode_pdf_bytes_with_spans(raw, cmaps.get(&cur_font));
                    line_text.push_str(&s);
                }
                if op.operator == "'" || op.operator == "\"" {
                    scan_line(&line_text, &mut found);
                    line_text.clear();
                }
            }
            "TJ" => {
                if let Some(Object::Array(items)) = op.operands.first() {
                    for it in items {
                        if let Object::String(raw, _) = it {
                            let (s, _) = decode_pdf_bytes_with_spans(raw, cmaps.get(&cur_font));
                            line_text.push_str(&s);
                        }
                    }
                }
            }
            "Td" | "TD" | "Tm" | "T*" | "ET" => {
                scan_line(&line_text, &mut found);
                line_text.clear();
            }
            _ => {}
        }
    }
    scan_line(&line_text, &mut found);
    found.into_iter().collect()
}

fn redact_page_stream(
    doc: &mut Document,
    page_id: ObjectId,
    targets: &[String],
    rect_filters: &[RedactBox],
) -> Result<(usize, Vec<RedactBox>)> {
    if page_has_form_xobject(doc, page_id) {
        return Err(ToolError::new(
            ErrorCode::UnsupportedFormat,
            "không hỗ trợ che nội dung bên trong Form XObject PDF",
        ));
    }
    for sid in doc.get_page_contents(page_id) {
        if let Ok(Object::Stream(stream)) = doc.get_object(sid) {
            if stream.dict.get(b"Filter").is_ok() && stream.decompressed_content().is_err() {
                return Err(ToolError::new(
                    ErrorCode::UnsupportedFormat,
                    "content stream PDF dùng bộ lọc nén không hỗ trợ",
                ));
            }
        }
    }
    let mut content = doc.get_and_decode_page_content(page_id).map_err(|_| {
        ToolError::new(
            ErrorCode::UnsupportedFormat,
            "không giải mã được content stream PDF để che thông tin",
        )
    })?;
    let cmaps = page_font_cmaps(doc, page_id);
    let mut current_font: Vec<u8> = Vec::new();
    let mut font_size = 12.0f32;
    let (mut tx, mut ty) = (40.0f32, 40.0f32);
    let mut redactions = 0usize;
    let mut boxes = Vec::new();

    for op in &mut content.operations {
        match op.operator.as_str() {
            "BT" => {
                tx = 0.0;
                ty = 0.0;
            }
            "Tf" => {
                if let Some(name) = op.operands.first().and_then(|o| o.as_name().ok()) {
                    current_font = name.to_vec();
                }
                if let Some(sz) = op.operands.get(1).and_then(op_float) {
                    font_size = sz.abs().max(6.0);
                }
            }
            "Tm" => {
                if op.operands.len() >= 6 {
                    if let (Some(e), Some(f)) =
                        (op_float(&op.operands[4]), op_float(&op.operands[5]))
                    {
                        tx = e;
                        ty = f;
                    }
                }
            }
            "Td" | "TD" => {
                if op.operands.len() >= 2 {
                    if let (Some(dx), Some(dy)) =
                        (op_float(&op.operands[0]), op_float(&op.operands[1]))
                    {
                        tx += dx;
                        ty += dy;
                    }
                }
            }
            "Tj" | "'" | "\"" | "TJ" => {
                let mut seg_indices: Vec<usize> = Vec::new();
                if op.operator == "TJ" {
                    if let Some(Object::Array(items)) = op.operands.first() {
                        for (idx, item) in items.iter().enumerate() {
                            if matches!(item, Object::String(_, _)) {
                                seg_indices.push(idx);
                            }
                        }
                    }
                } else {
                    let target_idx = if op.operator == "\"" { 2 } else { 0 };
                    if matches!(op.operands.get(target_idx), Some(Object::String(_, _))) {
                        seg_indices.push(target_idx);
                    }
                }
                if seg_indices.is_empty() {
                    continue;
                }

                // Coordinate-only redaction when no text targets specified.
                if targets.is_empty() {
                    let hits_any = rect_filters.iter().any(|&(rx, ry, rw, rh)| {
                        tx >= rx && tx <= rx + rw && ty >= ry && ty <= ry + rh
                    });
                    if hits_any {
                        if op.operator == "TJ" {
                            if let Some(Object::Array(items)) = op.operands.first_mut() {
                                for idx in &seg_indices {
                                    if let Some(Object::String(b, _)) = items.get_mut(*idx) {
                                        b.clear();
                                    }
                                }
                            }
                        } else {
                            let target_idx = if op.operator == "\"" { 2 } else { 0 };
                            if let Some(Object::String(b, _)) = op.operands.get_mut(target_idx) {
                                b.clear();
                            }
                        }
                        redactions += 1;
                    }
                    continue;
                }

                let cmap = cmaps.get(&current_font);
                let mut combined = String::new();
                let mut global_spans: Vec<(usize, usize, usize, usize, usize)> = Vec::new();
                for (seg_pos, idx) in seg_indices.iter().enumerate() {
                    let raw_bytes: &[u8] = if op.operator == "TJ" {
                        match op.operands.first() {
                            Some(Object::Array(items)) => match items.get(*idx) {
                                Some(Object::String(b, _)) => b.as_slice(),
                                _ => &[],
                            },
                            _ => &[],
                        }
                    } else {
                        match op.operands.get(*idx) {
                            Some(Object::String(b, _)) => b.as_slice(),
                            _ => &[],
                        }
                    };
                    let (seg_str, spans) = decode_pdf_bytes_with_spans(raw_bytes, cmap);
                    let base = combined.len();
                    combined.push_str(&seg_str);
                    for (cs, ce, rs, re) in spans {
                        global_spans.push((base + cs, base + ce, seg_pos, rs, re));
                    }
                }

                let mut matched_ranges: Vec<(usize, usize)> = Vec::new();
                for t in targets {
                    if t.is_empty() {
                        continue;
                    }
                    let mut search_start = 0;
                    while let Some(pos) = combined[search_start..].find(t.as_str()) {
                        let abs_start = search_start + pos;
                        let abs_end = abs_start + t.len();
                        matched_ranges.push((abs_start, abs_end));
                        search_start = abs_end;
                    }
                }
                if matched_ranges.is_empty() {
                    continue;
                }

                let mut per_seg_deletes: Vec<Vec<(usize, usize)>> =
                    vec![Vec::new(); seg_indices.len()];
                for (cs, ce, seg_pos, rs, re) in &global_spans {
                    if matched_ranges.iter().any(|(ms, me)| *cs < *me && *ce > *ms) {
                        per_seg_deletes[*seg_pos].push((*rs, *re));
                    }
                }

                for (seg_pos, idx) in seg_indices.iter().enumerate() {
                    let dels = &per_seg_deletes[seg_pos];
                    if dels.is_empty() {
                        continue;
                    }
                    let bytes_mut: Option<&mut Vec<u8>> = if op.operator == "TJ" {
                        match op.operands.first_mut() {
                            Some(Object::Array(items)) => match items.get_mut(*idx) {
                                Some(Object::String(b, _)) => Some(b),
                                _ => None,
                            },
                            _ => None,
                        }
                    } else {
                        match op.operands.get_mut(*idx) {
                            Some(Object::String(b, _)) => Some(b),
                            _ => None,
                        }
                    };
                    if let Some(b) = bytes_mut {
                        let mut keep = vec![true; b.len()];
                        for &(rs, re) in dels {
                            for flag in keep.iter_mut().take(re.min(b.len())).skip(rs) {
                                *flag = false;
                            }
                        }
                        let mut filtered = Vec::with_capacity(b.len());
                        for (i, &byte) in b.iter().enumerate() {
                            if keep[i] {
                                filtered.push(byte);
                            }
                        }
                        *b = filtered;
                    }
                }
                redactions += matched_ranges.len();
                let est_w = (targets.iter().map(|t| t.chars().count()).max().unwrap_or(6) as f32
                    * font_size
                    * 0.55)
                    .max(24.0);
                boxes.push((tx, (ty - font_size * 0.25).max(0.0), est_w, font_size * 1.2));
            }
            _ => {}
        }
    }

    if redactions > 0 {
        let mut encoded = content
            .encode()
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
        if !encoded.ends_with(b"\n") {
            encoded.push(b'\n');
        }
        doc.change_page_content(page_id, encoded)
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    }
    Ok((redactions, boxes))
}

fn parse_redact_boxes(input: &Value) -> Vec<RedactBox> {
    let mut boxes = Vec::new();
    if let Some(arr) = input.get("box").and_then(Value::as_array) {
        let v: Vec<f32> = arr
            .iter()
            .filter_map(|x| x.as_f64().map(|f| f as f32))
            .collect();
        if v.len() == 4 {
            boxes.push((v[0], v[1], v[2].max(1.0), v[3].max(1.0)));
        }
    }
    if let Some(arr) = input.get("boxes").and_then(Value::as_array) {
        for item in arr {
            if let Some(a) = item.as_array() {
                let v: Vec<f32> = a
                    .iter()
                    .filter_map(|x| x.as_f64().map(|f| f as f32))
                    .collect();
                if v.len() == 4 {
                    boxes.push((v[0], v[1], v[2].max(1.0), v[3].max(1.0)));
                }
            } else if item.is_object() {
                boxes.push((
                    f64_or(item, "x", 40.0) as f32,
                    f64_or(item, "y", 40.0) as f32,
                    f64_or(item, "width", 120.0).max(1.0) as f32,
                    f64_or(item, "height", 24.0).max(1.0) as f32,
                ));
            }
        }
    }
    if boxes.is_empty()
        && (input.get("x").is_some()
            || input.get("y").is_some()
            || input.get("width").is_some()
            || input.get("height").is_some())
    {
        boxes.push((
            f64_or(input, "x", 40.0) as f32,
            f64_or(input, "y", 40.0) as f32,
            f64_or(input, "width", 200.0).max(1.0) as f32,
            f64_or(input, "height", 40.0).max(1.0) as f32,
        ));
    }
    boxes
}

fn parse_pii_kinds(input: &Value) -> Vec<String> {
    let mut kinds = Vec::new();
    if let Some(arr) = input.get("pii").and_then(Value::as_array) {
        for v in arr {
            if let Some(s) = v.as_str() {
                kinds.push(s.to_ascii_lowercase());
            }
        }
    } else if let Some(s) = input.get("pii").and_then(Value::as_str) {
        for part in s.split(',') {
            let p = part.trim().to_ascii_lowercase();
            if !p.is_empty() {
                kinds.push(p);
            }
        }
    } else if input.get("pii").and_then(Value::as_bool) == Some(true)
        || bool_or(input, "auto_pii", false)
    {
        kinds = vec![
            "email".to_owned(),
            "phone".to_owned(),
            "cccd".to_owned(),
            "card".to_owned(),
        ];
    }
    kinds
}

fn run_redact(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let data = bytes(input, opts)?;
    let mut doc = Document::load_mem(&data)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("PDF không hợp lệ: {e}")))?;

    // Fail closed if encrypted and caller did NOT provide a password!
    if doc.trailer.get(b"Encrypt").is_ok() {
        if let Some(pw) = str_field(input, &["password", "old_password"]) {
            super::crypto::decrypt_document(&mut doc, pw)?;
        } else {
            return Err(ToolError::new(
                ErrorCode::UnsupportedFormat,
                "PDF đã mã hoá; không hỗ trợ che thông tin khi chưa giải mã",
            ));
        }
    }
    if doc.trailer.get(b"Encrypt").is_ok() {
        return Err(ToolError::new(
            ErrorCode::UnsupportedFormat,
            "PDF vẫn ở trạng thái mã hoá; không thể che nội dung an toàn",
        ));
    }

    let mut base_targets: Vec<String> = Vec::new();
    if let Some(t) = str_field(
        input,
        &["redact", "target", "text", "pattern", "query", "find"],
    ) {
        if !t.is_empty() {
            base_targets.push(t.to_owned());
        }
    }
    if let Some(arr) = input.get("terms").and_then(Value::as_array) {
        for item in arr {
            if let Some(s) = item.as_str() {
                if !s.is_empty() {
                    base_targets.push(s.to_owned());
                }
            }
        }
    }

    let pii_kinds = parse_pii_kinds(input);
    let rect_boxes = parse_redact_boxes(input);

    if base_targets.is_empty() && pii_kinds.is_empty() && rect_boxes.is_empty() {
        return Err(ToolError::field(
            "text",
            "cần truyền `text`/`redact`, `pii` hoặc vùng toạ độ (`box`/`x`,`y`,`width`,`height`) để che",
        ));
    }

    let map = doc.get_pages();
    let pages: Vec<u32> = if input.get("pages").is_some() || input.get("range").is_some() {
        page_numbers(input)?
    } else {
        map.keys().copied().collect()
    };

    let blackout_color = parse_hex_color(
        str_field(input, &["color"]).unwrap_or("#000000"),
        [0.0, 0.0, 0.0],
    );
    let mut count = 0usize;
    let mut redacted_spans = 0usize;
    let mut all_targets_checked = base_targets.clone();

    for n in &pages {
        if let Some(&id) = map.get(n) {
            let mut page_targets = base_targets.clone();
            if !pii_kinds.is_empty() {
                let pii_hits = collect_pii_matches_on_page(&doc, id, &pii_kinds);
                for h in pii_hits {
                    if !page_targets.contains(&h) {
                        page_targets.push(h.clone());
                    }
                    if !all_targets_checked.contains(&h) {
                        all_targets_checked.push(h);
                    }
                }
            }
            let (removed, boxes) = redact_page_stream(&mut doc, id, &page_targets, &rect_boxes)?;
            redacted_spans += removed;
            let draw_boxes: Vec<RedactBox> =
                if !rect_boxes.is_empty() && base_targets.is_empty() && pii_kinds.is_empty() {
                    rect_boxes.clone()
                } else if !boxes.is_empty() {
                    boxes
                } else if !rect_boxes.is_empty() {
                    rect_boxes.clone()
                } else {
                    Vec::new()
                };
            if !draw_boxes.is_empty() {
                let mut ops = format!(
                    "\nq {:.3} {:.3} {:.3} rg ",
                    blackout_color[0], blackout_color[1], blackout_color[2]
                );
                for (rx, ry, rw, rh) in draw_boxes {
                    ops.push_str(&format!("{rx:.2} {ry:.2} {rw:.2} {rh:.2} re f "));
                }
                ops.push_str("Q\n");
                doc.add_page_contents(id, ops.into_bytes())
                    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            }
            count += 1;
        }
    }

    let out_bytes = save(&mut doc)?;
    if !all_targets_checked.is_empty() {
        if let Ok(after_text) = extract_text(&out_bytes) {
            if all_targets_checked
                .iter()
                .any(|t| after_text.contains(t.as_str()))
            {
                return Err(ToolError::new(
                    ErrorCode::UnsupportedFormat,
                    "không thể xóa hoàn toàn chuỗi đích khỏi content stream PDF",
                ));
            }
        }
    }
    Ok(ToolOutput {
        result: json!({
            "edited": count,
            "redactions": redacted_spans,
            "pii_modes": pii_kinds
        }),
        artifacts: vec![Artifact::new("redacted.pdf", "application/pdf", out_bytes)],
        warnings: vec![],
    })
}

// =========================================================================
// Stamps: page numbers, header/footer (6-slot), Bates, date, watermark
// =========================================================================

fn to_roman(mut n: u64, upper: bool) -> String {
    if n == 0 || n > 3999 {
        return n.to_string();
    }
    let table = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut s = String::new();
    for (val, sym) in table {
        while n >= val {
            s.push_str(sym);
            n -= val;
        }
    }
    if upper {
        s
    } else {
        s.to_ascii_lowercase()
    }
}

fn slot_coords(
    pos: &str,
    mbox: [f32; 4],
    margin_x: f32,
    margin_y: f32,
    font_sz: f32,
) -> (f32, f32, TextAlign) {
    let [x0, y0, x1, y1] = mbox;
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let top_y = (y1 - margin_y - font_sz * 0.85).max(y0 + 8.0);
    let bot_y = (y0 + margin_y).min(y1 - font_sz - 8.0);
    let left_x = x0 + margin_x;
    let right_x = x1 - margin_x;
    match pos.to_ascii_lowercase().as_str() {
        "top-left" => (left_x, top_y, TextAlign::Left),
        "top-center" | "top" => (cx, top_y, TextAlign::Center),
        "top-right" => (right_x, top_y, TextAlign::Right),
        "bottom-left" => (left_x, bot_y, TextAlign::Left),
        "bottom-right" => (right_x, bot_y, TextAlign::Right),
        "center" | "middle" => (cx, cy, TextAlign::Center),
        _ => (cx, bot_y, TextAlign::Center),
    }
}

fn format_date_str(input: &Value, opts: &ExecuteOptions) -> String {
    let now = effective_now_utc(opts);
    if let Some(raw) = str_field(input, &["date"]) {
        return raw.to_owned();
    }
    match str_field(input, &["format", "date_format"]).unwrap_or("YYYY-MM-DD") {
        "DD/MM/YYYY" | "dd/mm/yyyy" => now.format("%d/%m/%Y").to_string(),
        "DD-MM-YYYY" | "dd-mm-yyyy" => now.format("%d-%m-%Y").to_string(),
        "vi" => format!(
            "Ngày {} tháng {} năm {}",
            now.format("%d"),
            now.format("%m"),
            now.format("%Y")
        ),
        "iso" => now.to_rfc3339(),
        _ => now.format("%Y-%m-%d").to_string(),
    }
}

fn expand_template(tmpl: &str, n: u64, total: usize, date: &str, file: &str) -> String {
    tmpl.replace("{n}", &n.to_string())
        .replace("{page}", &n.to_string())
        .replace("{total}", &total.to_string())
        .replace("{roman}", &to_roman(n, false))
        .replace("{ROMAN}", &to_roman(n, true))
        .replace("{date}", date)
        .replace("{file}", file)
        .replace("{filename}", file)
}

fn run_stamps(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let (mut doc, _, _) = load_doc(input, opts)?;
    let pages_map = doc.get_pages();
    let total_pages = pages_map.len();
    let target_nums: HashSet<u32> = resolve_target_pages(&doc, input, true)?
        .into_iter()
        .collect();
    let skip_first = bool_or(input, "skip_first", false);

    let start = u64_or(input, "start", 1);
    let date_str = format_date_str(input, opts);
    let prefix = str_field(input, &["prefix"]).unwrap_or("");
    let suffix = str_field(input, &["suffix"]).unwrap_or("");
    let filename = str_field(input, &["filename", "name"]).unwrap_or("document.pdf");

    let mut font_ctx = PdfFontContext::new();
    let mut buffers: HashMap<ObjectId, PageEditBuffer> = HashMap::new();
    let mut stamped = 0usize;

    // Preload optional logo watermark image.
    let wm_logo_id: Option<(ObjectId, f32, f32)> = if slug == "chen-watermark-pdf" {
        if let Some(b64) = str_field(input, &["image_base64", "logo_base64"]) {
            if let Ok(raw) = decode_base64(b64) {
                if let Ok(img) = ::image::load_from_memory(&raw) {
                    let iw = img.width().max(1) as f32;
                    let ih = img.height().max(1) as f32;
                    let id = embed_dynamic_image(&mut doc, &img, 90)?;
                    Some((id, iw, ih))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    for (idx, (&pn, &pid)) in pages_map.iter().enumerate() {
        if !target_nums.contains(&pn) || (skip_first && idx == 0) {
            continue;
        }
        let mbox = effective_box(&doc, pid, 595.28, 841.89);
        let buf = buffers
            .entry(pid)
            .or_insert_with(|| PageEditBuffer::new(&doc, pid));
        let page_num_val = start + idx as u64;

        match slug {
            "danh-so-trang-pdf" => {
                let size = f64_or(input, "size", 10.0).clamp(6.0, 48.0) as f32;
                let margin = f64_or(input, "margin", 26.0).clamp(4.0, 200.0) as f32;
                let pos = str_field(input, &["position"]).unwrap_or("bottom-center");
                let color = parse_hex_color(
                    str_field(input, &["color"]).unwrap_or("#334155"),
                    [0.2, 0.25, 0.33],
                );
                let fmt = str_field(input, &["format", "template"]).unwrap_or("{n}");
                let body = match fmt {
                    "roman" => to_roman(page_num_val, false),
                    "ROMAN" => to_roman(page_num_val, true),
                    "of" => format!("{page_num_val} / {total_pages}"),
                    _ if fmt.contains('{') => {
                        expand_template(fmt, page_num_val, total_pages, &date_str, filename)
                    }
                    _ => format!("{page_num_val}"),
                };
                let full = format!("{prefix}{body}{suffix}");
                let (x, y, align) = slot_coords(pos, mbox, margin, margin, size);
                buf.used_sans = true;
                let font_res = buf.font_name_sans.clone();
                let style = TextStyle {
                    size,
                    color,
                    ..TextStyle::default()
                };
                buf.ops
                    .push_str(&font_ctx.draw_text_ops(&font_res, &full, x, y, &style, align, 0.0));
                stamped += 1;
            }
            "dau-trang-chan-trang-pdf" => {
                let size = f64_or(input, "size", 9.5).clamp(6.0, 36.0) as f32;
                let mx = f64_or(input, "margin_x", f64_or(input, "margin", 36.0)).clamp(4.0, 200.0)
                    as f32;
                let my = f64_or(input, "margin_y", f64_or(input, "margin", 24.0)).clamp(4.0, 200.0)
                    as f32;
                let color = parse_hex_color(
                    str_field(input, &["color"]).unwrap_or("#334155"),
                    [0.2, 0.25, 0.33],
                );
                let style = TextStyle {
                    size,
                    color,
                    ..TextStyle::default()
                };
                let slots: [(&str, Option<&str>); 6] = [
                    ("top-left", str_field(input, &["header_left"])),
                    ("top-center", str_field(input, &["header_center", "header"])),
                    ("top-right", str_field(input, &["header_right"])),
                    ("bottom-left", str_field(input, &["footer_left"])),
                    (
                        "bottom-center",
                        str_field(input, &["footer_center", "footer"]),
                    ),
                    ("bottom-right", str_field(input, &["footer_right"])),
                ];
                let any_slot = slots.iter().any(|(_, v)| v.is_some_and(|s| !s.is_empty()));
                buf.used_sans = true;
                let font_res = buf.font_name_sans.clone();
                if any_slot {
                    for (pos_key, val_opt) in slots {
                        if let Some(tmpl) = val_opt.filter(|s| !s.is_empty()) {
                            let rendered = expand_template(
                                tmpl,
                                page_num_val,
                                total_pages,
                                &date_str,
                                filename,
                            );
                            let (x, y, align) = slot_coords(pos_key, mbox, mx, my, size);
                            buf.ops.push_str(
                                &font_ctx
                                    .draw_text_ops(&font_res, &rendered, x, y, &style, align, 0.0),
                            );
                        }
                    }
                } else {
                    let fallback = format!("{prefix} · {page_num_val}");
                    let (x, y, align) = slot_coords("bottom-left", mbox, mx, my, size);
                    buf.ops.push_str(
                        &font_ctx.draw_text_ops(&font_res, &fallback, x, y, &style, align, 0.0),
                    );
                }
                stamped += 1;
            }
            "danh-so-bates-pdf" => {
                let digits = u64_or(input, "digits", 6).clamp(1, 12) as usize;
                let size = f64_or(input, "size", 10.0).clamp(6.0, 36.0) as f32;
                let margin = f64_or(input, "margin", 28.0).clamp(4.0, 200.0) as f32;
                let pos = str_field(input, &["position"]).unwrap_or("bottom-right");
                let color = parse_hex_color(
                    str_field(input, &["color"]).unwrap_or("#1e293b"),
                    [0.12, 0.16, 0.23],
                );
                let num_str = format!("{page_num_val:0width$}", width = digits);
                let text = format!("{prefix}{num_str}{suffix}");
                let (x, y, align) = slot_coords(pos, mbox, margin, margin, size);
                buf.used_sans = true;
                let font_res = buf.font_name_sans.clone();
                let style = TextStyle {
                    size,
                    color,
                    bold: true,
                    ..TextStyle::default()
                };
                buf.ops
                    .push_str(&font_ctx.draw_text_ops(&font_res, &text, x, y, &style, align, 0.0));
                stamped += 1;
            }
            "dong-dau-ngay-pdf" => {
                let size = f64_or(input, "size", 10.0).clamp(6.0, 36.0) as f32;
                let margin = f64_or(input, "margin", 28.0).clamp(4.0, 200.0) as f32;
                let pos = str_field(input, &["position"]).unwrap_or("bottom-left");
                let color = parse_hex_color(
                    str_field(input, &["color"]).unwrap_or("#0f172a"),
                    [0.06, 0.09, 0.16],
                );
                let text = format!("{prefix}{date_str}{suffix}");
                let (x, y, align) = slot_coords(pos, mbox, margin, margin, size);
                buf.used_sans = true;
                let font_res = buf.font_name_sans.clone();
                let style = TextStyle {
                    size,
                    color,
                    ..TextStyle::default()
                };
                buf.ops
                    .push_str(&font_ctx.draw_text_ops(&font_res, &text, x, y, &style, align, 0.0));
                stamped += 1;
            }
            _ => {
                // chen-watermark-pdf
                let opacity = f64_or(input, "opacity", 0.25).clamp(0.03, 1.0) as f32;
                let angle = f64_or(input, "angle", f64_or(input, "rotation", 45.0)) as f32;
                let tile = bool_or(input, "tile", false)
                    || str_field(input, &["position"])
                        .is_some_and(|p| p.eq_ignore_ascii_case("tile"));
                let pos = str_field(input, &["position"]).unwrap_or("center");
                let gs = buf.gs_for_opacity(opacity);

                if let Some((img_id, iw, ih)) = wm_logo_id {
                    let target_w = f64_or(input, "width", 180.0).clamp(16.0, 2000.0) as f32;
                    let dh = target_w * ih / iw;
                    let xname = "WmLogo".to_owned();
                    buf.xobjects.push((xname.clone(), img_id));
                    let coords: Vec<(f32, f32)> = if tile {
                        let pw = (mbox[2] - mbox[0]).max(100.0);
                        let ph = (mbox[3] - mbox[1]).max(100.0);
                        let sx = (target_w * 1.4).max(120.0);
                        let sy = (dh * 1.6).max(120.0);
                        let mut pts = Vec::new();
                        let mut y = mbox[1] + sy * 0.5;
                        while y < mbox[1] + ph {
                            let mut x = mbox[0] + sx * 0.5;
                            while x < mbox[0] + pw {
                                pts.push((x, y));
                                x += sx;
                            }
                            y += sy;
                        }
                        pts
                    } else {
                        let (cx, cy, _) = slot_coords(pos, mbox, 40.0, 40.0, dh);
                        vec![(cx, cy)]
                    };
                    let rad = angle.to_radians();
                    let (cos, sin) = (rad.cos(), rad.sin());
                    for (cx, cy) in coords {
                        buf.ops.push_str("q ");
                        if let Some(ref g) = gs {
                            buf.ops.push_str(&format!("/{g} gs "));
                        }
                        buf.ops.push_str(&format!(
                            "1 0 0 1 {cx:.2} {cy:.2} cm {cos:.5} {sin:.5} {:.5} {cos:.5} 0 0 cm \
                             {target_w:.2} 0 0 {dh:.2} {:.2} {:.2} cm /{xname} Do Q\n",
                            -sin,
                            -target_w * 0.5,
                            -dh * 0.5
                        ));
                    }
                } else {
                    let watermark = str_field(input, &["text"]).unwrap_or("OMNI UTILITY");
                    let size = f64_or(input, "size", 48.0).clamp(8.0, 240.0) as f32;
                    let color = parse_hex_color(
                        str_field(input, &["color"]).unwrap_or("#64748b"),
                        [0.39, 0.45, 0.55],
                    );
                    let style = TextStyle {
                        size,
                        color,
                        bold: bool_or(input, "bold", true),
                        ..TextStyle::default()
                    };
                    buf.used_sans = true;
                    let font_res = buf.font_name_sans.clone();
                    if tile {
                        let pw = (mbox[2] - mbox[0]).max(100.0);
                        let ph = (mbox[3] - mbox[1]).max(100.0);
                        let tw = font_ctx.measure_pt(watermark, size, false).max(60.0);
                        let step_x = (tw * 1.45).max(140.0);
                        let step_y = (size * 3.0).max(110.0);
                        let mut row_idx = 0usize;
                        let mut y = mbox[1] + step_y * 0.5;
                        while y < mbox[1] + ph {
                            let shift = if row_idx % 2 == 1 { step_x * 0.4 } else { 0.0 };
                            let mut x = mbox[0] + step_x * 0.4 + shift;
                            while x < mbox[0] + pw {
                                let ops = font_ctx.draw_text_ops_with_gs(
                                    &font_res,
                                    gs.as_deref(),
                                    watermark,
                                    x,
                                    y,
                                    &style,
                                    TextAlign::Center,
                                    angle,
                                );
                                buf.ops.push_str(&ops);
                                x += step_x;
                            }
                            row_idx += 1;
                            y += step_y;
                        }
                    } else {
                        let (x, y, align) = slot_coords(pos, mbox, 40.0, 40.0, size);
                        let ops = font_ctx.draw_text_ops_with_gs(
                            &font_res,
                            gs.as_deref(),
                            watermark,
                            x,
                            y,
                            &style,
                            align,
                            angle,
                        );
                        buf.ops.push_str(&ops);
                    }
                }
                stamped += 1;
            }
        }
    }

    let sans_id = if font_ctx.has_sans() {
        Some(font_ctx.embed_sans(&mut doc)?)
    } else {
        None
    };
    for (pid, buf) in buffers {
        buf.flush_to_doc(&mut doc, pid, sans_id, None)?;
    }

    let bytes = save(&mut doc)?;
    Ok(ToolOutput {
        result: json!({"stamped": stamped}),
        artifacts: vec![Artifact::new("stamped.pdf", "application/pdf", bytes)],
        warnings: vec![],
    })
}
