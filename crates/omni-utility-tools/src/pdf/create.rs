//! PDF document & image creation tools:
//! `van-ban-sang-pdf`, `markdown-sang-pdf`, `html-sang-pdf`,
//! `word-sang-pdf`, `powerpoint-sang-pdf`, `anh-sang-pdf`.

use crate::common::*;
use lopdf::{dictionary, Document, Object, ObjectId, Stream, StringFormat};
use omni_utility_core::{Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Read};

use super::{
    font::{PdfFontContext, TextAlign, TextStyle},
    new_pdf, page_numbers,
    pages::append_imported,
    paper_size_pts, parse_hex_color, save, unit_scale, MAX_OOXML_BYTES,
};

#[derive(Debug, Clone)]
pub(crate) struct TextRun {
    pub text: String,
    pub style: TextStyle,
    pub link: Option<String>,
    pub code_bg: bool,
}

impl TextRun {
    pub fn plain(text: impl Into<String>, size: f32) -> Self {
        Self {
            text: text.into(),
            style: TextStyle {
                size,
                ..TextStyle::default()
            },
            link: None,
            code_bg: false,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum DocBlock {
    Heading {
        level: u8,
        runs: Vec<TextRun>,
    },
    Paragraph {
        runs: Vec<TextRun>,
        align: TextAlign,
        indent: f32,
        quote: bool,
    },
    ListItem {
        marker: String,
        depth: usize,
        runs: Vec<TextRun>,
    },
    CodeBlock {
        code: String,
        lang: Option<String>,
    },
    Table {
        headers: Vec<Vec<TextRun>>,
        rows: Vec<Vec<Vec<TextRun>>>,
    },
    Rule,
    Image {
        data: Vec<u8>,
        max_width: Option<f32>,
        caption: Option<String>,
    },
    PageBreak,
}

struct PageAccum {
    ops: String,
    xobjects: Vec<(String, ObjectId)>,
    annots: Vec<ObjectId>,
    used_sans: bool,
    used_mono: bool,
}

impl PageAccum {
    fn new() -> Self {
        Self {
            ops: String::new(),
            xobjects: Vec::new(),
            annots: Vec::new(),
            used_sans: false,
            used_mono: false,
        }
    }
}

struct PdfLayoutBuilder {
    doc: Document,
    pages_root: ObjectId,
    fonts: PdfFontContext,
    page_w: f32,
    page_h: f32,
    margin_top: f32,
    margin_right: f32,
    margin_bottom: f32,
    margin_left: f32,
    base_font_size: f32,
    line_height: f32,
    pages: Vec<PageAccum>,
    cur_y: f32,
    img_counter: usize,
}

impl PdfLayoutBuilder {
    fn new(
        page_w: f32,
        page_h: f32,
        margins: [f32; 4], // top, right, bottom, left
        base_font_size: f32,
        line_height: f32,
    ) -> Result<Self> {
        let (doc, pages_root, _) = new_pdf()?;
        let cur_y = page_h - margins[0];
        Ok(Self {
            doc,
            pages_root,
            fonts: PdfFontContext::new(),
            page_w,
            page_h,
            margin_top: margins[0],
            margin_right: margins[1],
            margin_bottom: margins[2],
            margin_left: margins[3],
            base_font_size,
            line_height,
            pages: vec![PageAccum::new()],
            cur_y,
            img_counter: 0,
        })
    }

    fn content_w(&self) -> f32 {
        (self.page_w - self.margin_left - self.margin_right).max(36.0)
    }

    fn new_page(&mut self) {
        self.pages.push(PageAccum::new());
        self.cur_y = self.page_h - self.margin_top;
    }

    fn ensure_space(&mut self, needed_h: f32) {
        if self.cur_y - needed_h < self.margin_bottom
            && self.cur_y < self.page_h - self.margin_top - 4.0
        {
            self.new_page();
        }
    }

    fn cur_page_mut(&mut self) -> &mut PageAccum {
        if self.pages.is_empty() {
            self.pages.push(PageAccum::new());
        }
        let idx = self.pages.len() - 1;
        &mut self.pages[idx]
    }

    fn add_link_annot(&mut self, rect: [f32; 4], uri: &str) {
        let aid = self.doc.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Link",
            "Rect" => vec![
                Object::Real(rect[0]),
                Object::Real(rect[1]),
                Object::Real(rect[2]),
                Object::Real(rect[3]),
            ],
            "Border" => vec![0.into(), 0.into(), 0.into()],
            "A" => dictionary! {
                "Type" => "Action",
                "S" => "URI",
                "URI" => Object::String(uri.as_bytes().to_vec(), StringFormat::Literal),
            },
        });
        self.cur_page_mut().annots.push(aid);
    }

    fn render_runs(
        &mut self,
        runs: &[TextRun],
        x_start: f32,
        max_w: f32,
        align: TextAlign,
        quote: bool,
        preserve_ws: bool,
    ) {
        let mut flat_lines = wrap_styled_runs(&self.fonts, runs, max_w, preserve_ws);
        if flat_lines.is_empty() {
            let step = self.base_font_size * self.line_height;
            self.ensure_space(step);
            self.cur_y -= step;
            return;
        }
        for line_runs in &mut flat_lines {
            let max_sz = line_runs
                .iter()
                .map(|r| r.style.size)
                .fold(self.base_font_size, f32::max);
            let step = max_sz * self.line_height;
            self.ensure_space(step);

            let line_w: f32 = line_runs
                .iter()
                .map(|r| self.fonts.measure_pt(&r.text, r.style.size, r.style.mono))
                .sum();
            let mut x = match align {
                TextAlign::Left => x_start,
                TextAlign::Center => x_start + (max_w - line_w).max(0.0) * 0.5,
                TextAlign::Right => x_start + (max_w - line_w).max(0.0),
            };
            let baseline_y = self.cur_y - max_sz * 0.85;

            if quote {
                let qx = x_start - 10.0;
                let bg_x = x_start - 6.0;
                let bg_y = self.cur_y - step;
                let bg_w = max_w + 8.0;
                self.cur_page_mut().ops.push_str(&format!(
                    "q 0.97 0.98 0.99 rg {bg_x:.2} {bg_y:.2} {bg_w:.2} {step:.2} re f \
                     0.58 0.64 0.72 RG 2.2 w {qx:.2} {bg_y:.2} m {qx:.2} {:.2} l S Q\n",
                    bg_y + step
                ));
            }

            for seg in line_runs {
                if seg.text.is_empty() {
                    continue;
                }
                let sw = self
                    .fonts
                    .measure_pt(&seg.text, seg.style.size, seg.style.mono);
                if seg.code_bg {
                    let pad = 1.5;
                    let ry = baseline_y - seg.style.size * 0.2;
                    let rh = seg.style.size * 1.15;
                    self.cur_page_mut().ops.push_str(&format!(
                        "q 0.94 0.96 0.98 rg {:.2} {ry:.2} {:.2} {rh:.2} re f Q\n",
                        x - pad,
                        sw + pad * 2.0
                    ));
                }
                let font_res = if seg.style.mono {
                    "FOmniMono"
                } else {
                    "FOmniSans"
                };
                let ops = self.fonts.draw_text_ops(
                    font_res,
                    &seg.text,
                    x,
                    baseline_y,
                    &seg.style,
                    TextAlign::Left,
                    0.0,
                );
                {
                    let p = self.cur_page_mut();
                    p.ops.push_str(&ops);
                    if seg.style.mono {
                        p.used_mono = true;
                    } else {
                        p.used_sans = true;
                    }
                }
                if let Some(ref url) = seg.link {
                    self.add_link_annot(
                        [
                            x,
                            baseline_y - seg.style.size * 0.25,
                            x + sw,
                            baseline_y + seg.style.size * 0.9,
                        ],
                        url,
                    );
                }
                x += sw;
            }
            self.cur_y -= step;
        }
    }

    fn add_block(&mut self, block: DocBlock, preserve_ws: bool) {
        match block {
            DocBlock::Heading { level, mut runs } => {
                let sz = match level {
                    1 => self.base_font_size * 1.75,
                    2 => self.base_font_size * 1.45,
                    3 => self.base_font_size * 1.25,
                    4 => self.base_font_size * 1.12,
                    _ => self.base_font_size * 1.04,
                };
                for r in &mut runs {
                    r.style.size = sz;
                    r.style.bold = true;
                    if r.style.color == TextStyle::default().color {
                        r.style.color = [0.06, 0.09, 0.16];
                    }
                }
                self.cur_y -= 6.0;
                self.ensure_space(sz * 1.8);
                let ml = self.margin_left;
                let cw = self.content_w();
                self.render_runs(&runs, ml, cw, TextAlign::Left, false, false);
                if level <= 2 {
                    let y = self.cur_y + 2.0;
                    let lw = if level == 1 { 0.8 } else { 0.5 };
                    self.cur_page_mut().ops.push_str(&format!(
                        "q 0.85 0.88 0.92 RG {lw} w {ml:.2} {y:.2} m {:.2} {y:.2} l S Q\n",
                        ml + cw
                    ));
                    self.cur_y -= 4.0;
                }
                self.cur_y -= 4.0;
            }
            DocBlock::Paragraph {
                runs,
                align,
                indent,
                quote,
            } => {
                let ml = self.margin_left + indent;
                let cw = (self.content_w() - indent).max(36.0);
                self.render_runs(&runs, ml, cw, align, quote, preserve_ws);
                self.cur_y -= self.base_font_size * 0.45;
            }
            DocBlock::ListItem {
                marker,
                depth,
                runs,
            } => {
                let indent = (depth as f32) * 16.0;
                let marker_x = self.margin_left + indent + 4.0;
                let text_x = self.margin_left + indent + 18.0;
                let cw = (self.content_w() - indent - 18.0).max(36.0);
                let first_sz = runs
                    .first()
                    .map(|r| r.style.size)
                    .unwrap_or(self.base_font_size);
                self.ensure_space(first_sz * self.line_height);
                let marker_y = self.cur_y - first_sz * 0.85;
                let marker_style = TextStyle {
                    size: first_sz,
                    bold: true,
                    color: [0.15, 0.35, 0.55],
                    ..TextStyle::default()
                };
                let m_ops = self.fonts.draw_text_ops(
                    "FOmniSans",
                    &marker,
                    marker_x,
                    marker_y,
                    &marker_style,
                    TextAlign::Left,
                    0.0,
                );
                {
                    let p = self.cur_page_mut();
                    p.ops.push_str(&m_ops);
                    p.used_sans = true;
                }
                self.render_runs(&runs, text_x, cw, TextAlign::Left, false, false);
                self.cur_y -= self.base_font_size * 0.2;
            }
            DocBlock::CodeBlock { code, lang } => {
                let code_sz = (self.base_font_size * 0.88).clamp(8.0, 14.0);
                let ml = self.margin_left;
                let cw = self.content_w();
                let pad = 8.0;
                let wrapped = self
                    .fonts
                    .wrap_text(&code, cw - pad * 2.0, code_sz, true, true);
                let step = code_sz * 1.38;
                self.cur_y -= 3.0;
                if let Some(lang_tag) = lang.as_deref().filter(|l| !l.trim().is_empty()) {
                    let hdr_sz = (code_sz * 0.82).max(7.5);
                    let hdr_step = hdr_sz * 1.4;
                    self.ensure_space(hdr_step + step);
                    let hy = self.cur_y - hdr_step;
                    self.cur_page_mut().ops.push_str(&format!(
                        "q 0.90 0.92 0.95 rg {ml:.2} {hy:.2} {cw:.2} {hdr_step:.2} re f Q\n"
                    ));
                    let hstyle = TextStyle {
                        size: hdr_sz,
                        mono: true,
                        bold: true,
                        color: [0.28, 0.34, 0.45],
                        ..TextStyle::default()
                    };
                    let hops = self.fonts.draw_text_ops(
                        "FOmniMono",
                        lang_tag,
                        ml + pad,
                        hy + hdr_step * 0.25,
                        &hstyle,
                        TextAlign::Left,
                        0.0,
                    );
                    let p = self.cur_page_mut();
                    p.ops.push_str(&hops);
                    p.used_mono = true;
                    self.cur_y -= hdr_step;
                }
                for line in wrapped {
                    self.ensure_space(step + 2.0);
                    let by = self.cur_y - step;
                    self.cur_page_mut().ops.push_str(&format!(
                        "q 0.96 0.97 0.98 rg {ml:.2} {by:.2} {cw:.2} {step:.2} re f \
                         0.86 0.89 0.93 RG 0.4 w {ml:.2} {by:.2} m {ml:.2} {:.2} l {:.2} {by:.2} m {:.2} {:.2} l S Q\n",
                        by + step,
                        ml + cw,
                        ml + cw,
                        by + step
                    ));
                    if !line.is_empty() {
                        let style = TextStyle {
                            size: code_sz,
                            mono: true,
                            color: [0.10, 0.14, 0.22],
                            ..TextStyle::default()
                        };
                        let ops = self.fonts.draw_text_ops(
                            "FOmniMono",
                            &line,
                            ml + pad,
                            by + step * 0.22,
                            &style,
                            TextAlign::Left,
                            0.0,
                        );
                        let p = self.cur_page_mut();
                        p.ops.push_str(&ops);
                        p.used_mono = true;
                    }
                    self.cur_y -= step;
                }
                self.cur_y -= 6.0;
            }
            DocBlock::Table { headers, rows } => {
                let n_cols = headers
                    .len()
                    .max(rows.iter().map(Vec::len).max().unwrap_or(0))
                    .max(1);
                let ml = self.margin_left;
                let cw = self.content_w();
                let col_w = cw / n_cols as f32;
                let cell_pad = 5.0;
                let cell_font_sz = (self.base_font_size * 0.92).clamp(8.0, 14.0);
                let cell_step = cell_font_sz * 1.32;

                let mut all_rows: Vec<(bool, Vec<Vec<TextRun>>)> = Vec::new();
                if !headers.is_empty() {
                    all_rows.push((true, headers));
                }
                for r in rows {
                    all_rows.push((false, r));
                }

                self.cur_y -= 4.0;
                for (is_header, cells) in all_rows {
                    let mut wrapped_cells: Vec<Vec<Vec<TextRun>>> = Vec::with_capacity(n_cols);
                    let mut max_lines = 1usize;
                    for col_idx in 0..n_cols {
                        let mut cell_runs = cells.get(col_idx).cloned().unwrap_or_default();
                        for r in &mut cell_runs {
                            r.style.size = cell_font_sz;
                            if is_header {
                                r.style.bold = true;
                            }
                        }
                        let wrapped = wrap_styled_runs(
                            &self.fonts,
                            &cell_runs,
                            (col_w - cell_pad * 2.0).max(16.0),
                            false,
                        );
                        max_lines = max_lines.max(wrapped.len().max(1));
                        wrapped_cells.push(wrapped);
                    }

                    let row_h = (max_lines as f32 * cell_step) + cell_pad * 2.0;
                    self.ensure_space(row_h);
                    let row_bottom = self.cur_y - row_h;

                    for (col_idx, cell_lines) in wrapped_cells.into_iter().enumerate() {
                        let cx = ml + col_idx as f32 * col_w;
                        if is_header {
                            self.cur_page_mut().ops.push_str(&format!(
                                "q 0.93 0.95 0.98 rg {cx:.2} {row_bottom:.2} {col_w:.2} {row_h:.2} re f Q\n"
                            ));
                        }
                        self.cur_page_mut().ops.push_str(&format!(
                            "q 0.78 0.82 0.88 RG 0.6 w {cx:.2} {row_bottom:.2} {col_w:.2} {row_h:.2} re S Q\n"
                        ));
                        let mut ly = self.cur_y - cell_pad - cell_font_sz * 0.85;
                        for line_runs in cell_lines {
                            let mut lx = cx + cell_pad;
                            for seg in line_runs {
                                let sw = self.fonts.measure_pt(
                                    &seg.text,
                                    seg.style.size,
                                    seg.style.mono,
                                );
                                let font_res = if seg.style.mono {
                                    "FOmniMono"
                                } else {
                                    "FOmniSans"
                                };
                                let ops = self.fonts.draw_text_ops(
                                    font_res,
                                    &seg.text,
                                    lx,
                                    ly,
                                    &seg.style,
                                    TextAlign::Left,
                                    0.0,
                                );
                                let p = self.cur_page_mut();
                                p.ops.push_str(&ops);
                                if seg.style.mono {
                                    p.used_mono = true;
                                } else {
                                    p.used_sans = true;
                                }
                                lx += sw;
                            }
                            ly -= cell_step;
                        }
                    }
                    self.cur_y -= row_h;
                }
                self.cur_y -= 6.0;
            }
            DocBlock::Rule => {
                self.ensure_space(12.0);
                let y = self.cur_y - 5.0;
                let ml = self.margin_left;
                let x2 = ml + self.content_w();
                self.cur_page_mut().ops.push_str(&format!(
                    "q 0.80 0.84 0.89 RG 0.8 w {ml:.2} {y:.2} m {x2:.2} {y:.2} l S Q\n"
                ));
                self.cur_y -= 12.0;
            }
            DocBlock::Image {
                data,
                max_width,
                caption,
            } => {
                if let Ok(img) = ::image::load_from_memory(&data) {
                    let (iw, ih) = (img.width().max(1) as f32, img.height().max(1) as f32);
                    let avail_w = max_width
                        .unwrap_or_else(|| self.content_w())
                        .min(self.content_w());
                    let avail_h =
                        (self.page_h - self.margin_top - self.margin_bottom - 20.0).max(48.0);
                    let scale = (avail_w / iw).min(avail_h / ih).min(1.0);
                    let dw = iw * scale;
                    let dh = ih * scale;
                    self.ensure_space(dh + 8.0);
                    if let Ok(img_id) = embed_dynamic_image(&mut self.doc, &img, 88) {
                        let xname = format!("Img{}", self.img_counter);
                        self.img_counter += 1;
                        let ix = self.margin_left;
                        let iy = self.cur_y - dh;
                        let p = self.cur_page_mut();
                        p.xobjects.push((xname.clone(), img_id));
                        p.ops.push_str(&format!(
                            "q {dw:.2} 0 0 {dh:.2} {ix:.2} {iy:.2} cm /{xname} Do Q\n"
                        ));
                        self.cur_y -= dh + 6.0;
                    }
                }
                if let Some(cap) = caption.filter(|c| !c.is_empty()) {
                    let ml = self.margin_left;
                    let cw = self.content_w();
                    let mut r = TextRun::plain(cap, (self.base_font_size * 0.88).max(8.5));
                    r.style.italic = true;
                    r.style.color = [0.35, 0.42, 0.52];
                    self.render_runs(&[r], ml, cw, TextAlign::Left, false, false);
                }
            }
            DocBlock::PageBreak => {
                self.new_page();
            }
        }
    }

    fn finish(mut self) -> Result<(Vec<u8>, usize)> {
        let sans_id = if self.fonts.has_sans() {
            Some(self.fonts.embed_sans(&mut self.doc)?)
        } else {
            None
        };
        let mono_id = if self.fonts.has_mono() {
            Some(self.fonts.embed_mono(&mut self.doc)?)
        } else {
            None
        };

        let mut page_ids = Vec::with_capacity(self.pages.len());
        let pages = std::mem::take(&mut self.pages);
        for p in pages {
            let mut resources = lopdf::Dictionary::new();
            let mut font_dict = lopdf::Dictionary::new();
            if p.used_sans {
                if let Some(fid) = sans_id {
                    font_dict.set("FOmniSans", Object::Reference(fid));
                }
            }
            if p.used_mono {
                if let Some(fid) = mono_id {
                    font_dict.set("FOmniMono", Object::Reference(fid));
                }
            }
            if !font_dict.is_empty() {
                resources.set("Font", Object::Dictionary(font_dict));
            }
            if !p.xobjects.is_empty() {
                let mut xo = lopdf::Dictionary::new();
                for (name, id) in p.xobjects {
                    xo.set(name.as_bytes(), Object::Reference(id));
                }
                resources.set("XObject", Object::Dictionary(xo));
            }

            let mut cs = Stream::new(dictionary! {}, p.ops.into_bytes());
            let _ = cs.compress();
            let cid = self.doc.add_object(cs);
            let mut pd = dictionary! {
                "Type" => "Page",
                "Parent" => self.pages_root,
                "MediaBox" => vec![
                    Object::Real(0.0),
                    Object::Real(0.0),
                    Object::Real(self.page_w),
                    Object::Real(self.page_h),
                ],
                "Resources" => Object::Dictionary(resources),
                "Contents" => cid,
            };
            if !p.annots.is_empty() {
                pd.set(
                    "Annots",
                    Object::Array(p.annots.into_iter().map(Object::Reference).collect()),
                );
            }
            page_ids.push(self.doc.add_object(pd));
        }

        let count = page_ids.len();
        append_imported(&mut self.doc, self.pages_root, &page_ids);
        let bytes = save(&mut self.doc)?;
        Ok((bytes, count))
    }
}

/// Word-wrap mixed styled runs cleanly without dropping spaces or splitting mid-word.
fn wrap_styled_runs(
    fonts: &PdfFontContext,
    runs: &[TextRun],
    max_w: f32,
    preserve_ws: bool,
) -> Vec<Vec<TextRun>> {
    let mut lines: Vec<Vec<TextRun>> = vec![Vec::new()];
    let mut cur_w = 0.0f32;

    for run in runs {
        for (line_idx, raw_part) in run.text.split('\n').enumerate() {
            if line_idx > 0 {
                lines.push(Vec::new());
                cur_w = 0.0;
            }
            let part = raw_part.trim_end_matches('\r');
            if part.is_empty() {
                continue;
            }
            let tokens: Vec<String> = if preserve_ws {
                split_ws_tokens(part)
            } else {
                split_word_tokens(part)
            };
            for tok in tokens {
                let tw = fonts.measure_pt(&tok, run.style.size, run.style.mono);
                if cur_w + tw <= max_w || (lines.last().is_some_and(Vec::is_empty) && tw <= max_w) {
                    push_run_piece(lines.last_mut(), run, tok);
                    cur_w += tw;
                } else if tw > max_w {
                    for ch in tok.chars() {
                        let s = ch.to_string();
                        let cw = fonts.measure_pt(&s, run.style.size, run.style.mono);
                        if cur_w + cw > max_w && !lines.last().is_some_and(Vec::is_empty) {
                            lines.push(Vec::new());
                            cur_w = 0.0;
                        }
                        push_run_piece(lines.last_mut(), run, s);
                        cur_w += cw;
                    }
                } else {
                    lines.push(Vec::new());
                    cur_w = 0.0;
                    let trimmed = if preserve_ws {
                        tok.as_str()
                    } else {
                        tok.trim_start()
                    };
                    if !trimmed.is_empty() {
                        let trimmed_w = fonts.measure_pt(trimmed, run.style.size, run.style.mono);
                        push_run_piece(lines.last_mut(), run, trimmed.to_owned());
                        cur_w = trimmed_w;
                    }
                }
            }
        }
    }
    while lines.len() > 1 && lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

fn push_run_piece(line_opt: Option<&mut Vec<TextRun>>, tmpl: &TextRun, text: String) {
    let Some(line) = line_opt else { return };
    if let Some(last) = line.last_mut() {
        let same_style = last.style.size == tmpl.style.size
            && last.style.bold == tmpl.style.bold
            && last.style.italic == tmpl.style.italic
            && last.style.underline == tmpl.style.underline
            && last.style.strikeout == tmpl.style.strikeout
            && last.style.mono == tmpl.style.mono
            && last.style.color == tmpl.style.color
            && last.link == tmpl.link
            && last.code_bg == tmpl.code_bg;
        if same_style {
            last.text.push_str(&text);
            return;
        }
    }
    line.push(TextRun {
        text,
        style: tmpl.style.clone(),
        link: tmpl.link.clone(),
        code_bg: tmpl.code_bg,
    });
}

fn split_ws_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_ws = false;
    for ch in s.chars() {
        let ws = ch == ' ' || ch == '\t';
        if !cur.is_empty() && ws != prev_ws {
            out.push(std::mem::take(&mut cur));
        }
        if ch == '\t' {
            cur.push_str("    ");
        } else {
            cur.push(ch);
        }
        prev_ws = ws;
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn split_word_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_ws = false;
    for ch in s.chars() {
        let ws = ch.is_whitespace();
        if !cur.is_empty() && ws != in_ws {
            out.push(std::mem::take(&mut cur));
        }
        cur.push(if ws { ' ' } else { ch });
        in_ws = ws;
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub(crate) fn embed_dynamic_image(
    doc: &mut Document,
    img: &::image::DynamicImage,
    quality: u8,
) -> Result<ObjectId> {
    let has_alpha = match img {
        ::image::DynamicImage::ImageRgba8(rgba) => rgba.pixels().any(|p| p.0[3] < 255),
        ::image::DynamicImage::ImageLumaA8(la) => la.pixels().any(|p| p.0[1] < 255),
        _ => false,
    };
    let (w, h) = (img.width(), img.height());
    let smask_id = if has_alpha {
        let rgba = img.to_rgba8();
        let alpha: Vec<u8> = rgba.pixels().map(|p| p.0[3]).collect();
        let mut sm = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => w as i64,
                "Height" => h as i64,
                "ColorSpace" => "DeviceGray",
                "BitsPerComponent" => 8,
            },
            alpha,
        );
        let _ = sm.compress();
        Some(doc.add_object(sm))
    } else {
        None
    };

    let rgb = if has_alpha {
        // Composite over white in RGB stream? Wait: PDF viewer composites RGB against page using SMask,
        // so keeping raw RGB values avoids double-premultiplication halos (or white-blending semi-transparent).
        let rgba = img.to_rgba8();
        let mut raw = Vec::with_capacity((w * h * 3) as usize);
        for p in rgba.pixels() {
            raw.push(p.0[0]);
            raw.push(p.0[1]);
            raw.push(p.0[2]);
        }
        ::image::RgbImage::from_raw(w, h, raw).unwrap_or_else(|| img.to_rgb8())
    } else {
        img.to_rgb8()
    };

    let mut jpg_buf = Vec::new();
    let mut enc = ::image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg_buf, quality);
    enc.encode(rgb.as_raw(), w, h, ::image::ExtendedColorType::Rgb8)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;

    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => w as i64,
        "Height" => h as i64,
        "ColorSpace" => "DeviceRGB",
        "BitsPerComponent" => 8,
        "Filter" => "DCTDecode",
    };
    if let Some(smid) = smask_id {
        dict.set("SMask", Object::Reference(smid));
    }
    Ok(doc.add_object(Stream::new(dict, jpg_buf)))
}

pub(crate) fn images_to_pdf_raw(
    images: Vec<::image::DynamicImage>,
    quality: u8,
) -> Result<Vec<u8>> {
    let (mut doc, pages_root, _) = new_pdf()?;
    let mut kids = Vec::new();
    for img in images {
        let (w, h) = (img.width().max(1), img.height().max(1));
        let img_id = embed_dynamic_image(&mut doc, &img, quality)?;
        let scale = (595.28 / w as f32).min(841.89 / h as f32) * 0.96;
        let dw = w as f32 * scale;
        let dh = h as f32 * scale;
        let x = (595.28 - dw) / 2.0;
        let y = (841.89 - dh) / 2.0;
        let content = format!("q {dw:.2} 0 0 {dh:.2} {x:.2} {y:.2} cm /Im0 Do Q\n");
        let mut cs = Stream::new(dictionary! {}, content.into_bytes());
        let _ = cs.compress();
        let content_id = doc.add_object(cs);
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_root,
            "MediaBox" => vec![0.into(), 0.into(), Object::Real(595.28), Object::Real(841.89)],
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => img_id } },
            "Contents" => content_id,
        });
        kids.push(page_id);
    }
    append_imported(&mut doc, pages_root, &kids);
    save(&mut doc)
}

fn resolve_page_layout_opts(input: &Value) -> (f32, f32, [f32; 4], f32, f32) {
    let scale = unit_scale(str_field(input, &["unit"]).unwrap_or("pt"));
    let paper = str_field(input, &["paper_size", "size", "paper"]).unwrap_or("A4");
    let (bw, bh) = if paper.eq_ignore_ascii_case("custom") {
        (
            f64_or(input, "page_width", f64_or(input, "width", 595.28)).clamp(72.0, 14400.0) as f32
                * scale,
            f64_or(input, "page_height", f64_or(input, "height", 841.89)).clamp(72.0, 14400.0)
                as f32
                * scale,
        )
    } else if input.get("page_width").is_some() || input.get("page_height").is_some() {
        (
            f64_or(input, "page_width", 595.28).clamp(72.0, 14400.0) as f32 * scale,
            f64_or(input, "page_height", 841.89).clamp(72.0, 14400.0) as f32 * scale,
        )
    } else {
        paper_size_pts(paper).unwrap_or((595.28, 841.89))
    };
    let orient = str_field(input, &["orientation"]).unwrap_or("portrait");
    let (pw, ph) = if orient == "landscape" {
        (bw.max(bh), bw.min(bh))
    } else {
        (bw.min(bh), bw.max(bh))
    };

    let m_default = f64_or(input, "margin", 42.52).clamp(0.0, 300.0) as f32
        * if input.get("margin").is_some() {
            scale
        } else {
            1.0
        };
    let margins = [
        input
            .get("margin_top")
            .and_then(Value::as_f64)
            .map(|v| (v as f32 * scale).clamp(0.0, 300.0))
            .unwrap_or(m_default),
        input
            .get("margin_right")
            .and_then(Value::as_f64)
            .map(|v| (v as f32 * scale).clamp(0.0, 300.0))
            .unwrap_or(m_default),
        input
            .get("margin_bottom")
            .and_then(Value::as_f64)
            .map(|v| (v as f32 * scale).clamp(0.0, 300.0))
            .unwrap_or(m_default),
        input
            .get("margin_left")
            .and_then(Value::as_f64)
            .map(|v| (v as f32 * scale).clamp(0.0, 300.0))
            .unwrap_or(m_default),
    ];
    let font_size = f64_or(input, "font_size", 11.0).clamp(6.0, 48.0) as f32;
    let line_height = f64_or(input, "line_height", 1.42).clamp(1.0, 3.0) as f32;
    (pw, ph, margins, font_size, line_height)
}

fn read_text_or_file(input: &Value, keys: &[&str], opts: &ExecuteOptions) -> String {
    if let Some(s) = str_field(input, keys) {
        return s.to_owned();
    }
    if input.get("file_base64").is_some()
        || input.get("data_uri").is_some()
        || input.get("path").is_some()
        || input.get("file").is_some()
    {
        if let Ok(b) = bytes(input, opts) {
            return String::from_utf8_lossy(&b).into_owned();
        }
    }
    String::new()
}

pub(crate) fn run_create(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "van-ban-sang-pdf" => {
            let raw = read_text_or_file(input, &["text", "content", "value", "source"], opts);
            let (pw, ph, margins, font_sz, lh) = resolve_page_layout_opts(input);
            let mono = str_field(input, &["font"]).is_some_and(|f| f.eq_ignore_ascii_case("mono"));
            let mut builder = PdfLayoutBuilder::new(pw, ph, margins, font_sz, lh)?;
            for line in raw.split('\n') {
                let clean = line.trim_end_matches('\r');
                if clean.is_empty() {
                    builder.add_block(
                        DocBlock::Paragraph {
                            runs: vec![],
                            align: TextAlign::Left,
                            indent: 0.0,
                            quote: false,
                        },
                        true,
                    );
                } else {
                    let mut r = TextRun::plain(clean, font_sz);
                    r.style.mono = mono;
                    builder.render_runs(
                        &[r],
                        builder.margin_left,
                        builder.content_w(),
                        TextAlign::Left,
                        false,
                        true,
                    );
                }
            }
            let (bytes, pages) = builder.finish()?;
            Ok(ToolOutput {
                result: json!({"pages": pages}),
                artifacts: vec![Artifact::new("document.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "markdown-sang-pdf" => {
            let raw = read_text_or_file(input, &["markdown", "text", "content", "source"], opts);
            let (pw, ph, margins, font_sz, lh) = resolve_page_layout_opts(input);
            let blocks = parse_markdown_blocks(&raw, font_sz);
            let mut builder = PdfLayoutBuilder::new(pw, ph, margins, font_sz, lh)?;
            for b in blocks {
                builder.add_block(b, false);
            }
            let (bytes, pages) = builder.finish()?;
            Ok(ToolOutput {
                result: json!({"pages": pages}),
                artifacts: vec![Artifact::new("document.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "html-sang-pdf" => {
            let raw = read_text_or_file(input, &["html", "text", "content", "source"], opts);
            let (pw, ph, margins, font_sz, lh) = resolve_page_layout_opts(input);
            let blocks = parse_html_blocks(&raw, font_sz);
            let mut builder = PdfLayoutBuilder::new(pw, ph, margins, font_sz, lh)?;
            for b in blocks {
                builder.add_block(b, false);
            }
            let (bytes, pages) = builder.finish()?;
            Ok(ToolOutput {
                result: json!({"pages": pages}),
                artifacts: vec![Artifact::new("document.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "word-sang-pdf" => {
            let data = bytes(input, opts)?;
            let (pw, ph, margins, font_sz, lh) = resolve_page_layout_opts(input);
            let (blocks, chars) = parse_docx_blocks(&data, font_sz)?;
            let mut builder = PdfLayoutBuilder::new(pw, ph, margins, font_sz, lh)?;
            for b in blocks {
                builder.add_block(b, false);
            }
            let (bytes, pages) = builder.finish()?;
            Ok(ToolOutput {
                result: json!({"chars": chars, "pages": pages}),
                artifacts: vec![Artifact::new("converted.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "powerpoint-sang-pdf" => {
            let data = bytes(input, opts)?;
            pptx_to_pdf(&data)
        }
        "anh-sang-pdf" => images_input_to_pdf(input, opts),
        _ => Err(ToolError::new(ErrorCode::NotFound, "unknown create slug")),
    }
}

// =========================================================================
// Markdown AST -> DocBlock via pulldown-cmark
// =========================================================================

fn parse_markdown_blocks(md: &str, base_sz: f32) -> Vec<DocBlock> {
    use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_FOOTNOTES);

    let parser = Parser::new_ext(md, opts);
    let mut blocks: Vec<DocBlock> = Vec::new();

    #[derive(Clone)]
    struct ListState {
        ordered: bool,
        next_num: u64,
    }

    let mut bold = 0usize;
    let mut italic = 0usize;
    let mut strike = 0usize;
    let mut in_heading: Option<u8> = None;
    let mut in_blockquote = 0usize;
    let mut in_code_block: Option<(String, Option<String>)> = None;
    let mut link_stack: Vec<String> = Vec::new();
    let mut list_stack: Vec<ListState> = Vec::new();
    let mut cur_runs: Vec<TextRun> = Vec::new();
    let mut pending_task: Option<bool> = None;
    let mut pending_list_marker: Option<(String, usize)> = None;

    // Table state
    let mut in_table = false;
    let mut in_table_head = false;
    let mut cur_headers: Vec<Vec<TextRun>> = Vec::new();
    let mut cur_rows: Vec<Vec<Vec<TextRun>>> = Vec::new();
    let mut cur_row: Vec<Vec<TextRun>> = Vec::new();
    let mut in_image: Option<(String, String)> = None;

    let make_style = |b: usize, i: usize, s: usize, has_link: bool, sz: f32| -> TextStyle {
        TextStyle {
            size: sz,
            bold: b > 0,
            italic: i > 0,
            strikeout: s > 0,
            underline: has_link,
            color: if has_link {
                [0.10, 0.35, 0.78]
            } else {
                [0.06, 0.09, 0.16]
            },
            ..TextStyle::default()
        }
    };

    let flush_inline = |runs: &mut Vec<TextRun>,
                        blocks: &mut Vec<DocBlock>,
                        heading: Option<u8>,
                        quote: usize,
                        marker: &mut Option<(String, usize)>| {
        if let Some(lvl) = heading {
            if !runs.is_empty() {
                blocks.push(DocBlock::Heading {
                    level: lvl,
                    runs: std::mem::take(runs),
                });
            }
        } else if let Some((m, d)) = marker.take() {
            blocks.push(DocBlock::ListItem {
                marker: m,
                depth: d,
                runs: std::mem::take(runs),
            });
        } else if !runs.is_empty() {
            blocks.push(DocBlock::Paragraph {
                runs: std::mem::take(runs),
                align: TextAlign::Left,
                indent: if quote > 0 { 14.0 } else { 0.0 },
                quote: quote > 0,
            });
        }
    };

    for ev in parser {
        match ev {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    let lvl = match level {
                        HeadingLevel::H1 => 1,
                        HeadingLevel::H2 => 2,
                        HeadingLevel::H3 => 3,
                        HeadingLevel::H4 => 4,
                        HeadingLevel::H5 => 5,
                        HeadingLevel::H6 => 6,
                    };
                    in_heading = Some(lvl);
                    cur_runs.clear();
                }
                Tag::Paragraph => {
                    cur_runs.clear();
                }
                Tag::BlockQuote(_) => {
                    in_blockquote += 1;
                }
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(l) if !l.is_empty() => Some(l.into_string()),
                        _ => None,
                    };
                    in_code_block = Some((String::new(), lang));
                }
                Tag::List(start_num) => {
                    flush_inline(
                        &mut cur_runs,
                        &mut blocks,
                        in_heading,
                        in_blockquote,
                        &mut pending_list_marker,
                    );
                    list_stack.push(ListState {
                        ordered: start_num.is_some(),
                        next_num: start_num.unwrap_or(1),
                    });
                }
                Tag::Item => {
                    cur_runs.clear();
                    pending_task = None;
                    let depth = list_stack.len().saturating_sub(1);
                    let marker = if let Some(top) = list_stack.last_mut() {
                        if top.ordered {
                            let n = top.next_num;
                            top.next_num += 1;
                            format!("{n}.")
                        } else if depth.is_multiple_of(2) {
                            "•".to_owned()
                        } else {
                            "-".to_owned()
                        }
                    } else {
                        "•".to_owned()
                    };
                    pending_list_marker = Some((marker, depth));
                }
                Tag::Table(_) => {
                    in_table = true;
                    cur_headers.clear();
                    cur_rows.clear();
                }
                Tag::TableHead => {
                    in_table_head = true;
                    cur_row.clear();
                }
                Tag::TableRow => {
                    cur_row.clear();
                }
                Tag::TableCell => {
                    cur_runs.clear();
                }
                Tag::Strong => bold += 1,
                Tag::Emphasis => italic += 1,
                Tag::Strikethrough => strike += 1,
                Tag::Link { dest_url, .. } => {
                    link_stack.push(dest_url.into_string());
                }
                Tag::Image {
                    dest_url, title, ..
                } => {
                    in_image = Some((dest_url.into_string(), title.into_string()));
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Heading(_) => {
                    flush_inline(
                        &mut cur_runs,
                        &mut blocks,
                        in_heading,
                        in_blockquote,
                        &mut pending_list_marker,
                    );
                    in_heading = None;
                }
                TagEnd::Paragraph => {
                    flush_inline(
                        &mut cur_runs,
                        &mut blocks,
                        in_heading,
                        in_blockquote,
                        &mut pending_list_marker,
                    );
                }
                TagEnd::BlockQuote(_) => {
                    in_blockquote = in_blockquote.saturating_sub(1);
                }
                TagEnd::CodeBlock => {
                    if let Some((code, lang)) = in_code_block.take() {
                        blocks.push(DocBlock::CodeBlock {
                            code: code.trim_end_matches('\n').to_owned(),
                            lang,
                        });
                    }
                }
                TagEnd::List(_) => {
                    list_stack.pop();
                }
                TagEnd::Item => {
                    if let Some(checked) = pending_task.take() {
                        if let Some((ref mut m, _)) = pending_list_marker {
                            *m = if checked { "☑" } else { "☐" }.to_owned();
                        }
                    }
                    flush_inline(
                        &mut cur_runs,
                        &mut blocks,
                        None,
                        in_blockquote,
                        &mut pending_list_marker,
                    );
                }
                TagEnd::TableCell => {
                    cur_row.push(std::mem::take(&mut cur_runs));
                }
                TagEnd::TableHead => {
                    in_table_head = false;
                    cur_headers = std::mem::take(&mut cur_row);
                }
                TagEnd::TableRow => {
                    if !in_table_head {
                        cur_rows.push(std::mem::take(&mut cur_row));
                    }
                }
                TagEnd::Table => {
                    in_table = false;
                    blocks.push(DocBlock::Table {
                        headers: std::mem::take(&mut cur_headers),
                        rows: std::mem::take(&mut cur_rows),
                    });
                }
                TagEnd::Strong => bold = bold.saturating_sub(1),
                TagEnd::Emphasis => italic = italic.saturating_sub(1),
                TagEnd::Strikethrough => strike = strike.saturating_sub(1),
                TagEnd::Link => {
                    link_stack.pop();
                }
                TagEnd::Image => {
                    if let Some((url, alt)) = in_image.take() {
                        if url.starts_with("data:image/") {
                            if let Ok(bytes) = decode_base64(&url) {
                                blocks.push(DocBlock::Image {
                                    data: bytes,
                                    max_width: None,
                                    caption: if alt.is_empty() { None } else { Some(alt) },
                                });
                            }
                        } else if !alt.is_empty() {
                            cur_runs.push(TextRun::plain(format!("[Ảnh: {alt}]"), base_sz));
                        }
                    }
                }
                _ => {}
            },
            Event::Text(t) => {
                if let Some((ref mut code, _)) = in_code_block {
                    code.push_str(&t);
                } else if let Some((_, ref mut alt)) = in_image {
                    alt.push_str(&t);
                } else {
                    if let Some(checked) = pending_task.take() {
                        if let Some((ref mut m, _)) = pending_list_marker {
                            *m = if checked { "☑" } else { "☐" }.to_owned();
                        }
                    }
                    let link = link_stack.last().cloned();
                    let style = make_style(bold, italic, strike, link.is_some(), base_sz);
                    cur_runs.push(TextRun {
                        text: t.into_string(),
                        style,
                        link,
                        code_bg: false,
                    });
                }
            }
            Event::Code(c) => {
                let link = link_stack.last().cloned();
                cur_runs.push(TextRun {
                    text: c.into_string(),
                    style: TextStyle {
                        size: (base_sz * 0.92).max(8.0),
                        mono: true,
                        bold: bold > 0,
                        color: [0.15, 0.22, 0.35],
                        ..TextStyle::default()
                    },
                    link,
                    code_bg: true,
                });
            }
            Event::SoftBreak => {
                if let Some((ref mut code, _)) = in_code_block {
                    code.push('\n');
                } else if !in_table {
                    cur_runs.push(TextRun::plain(" ", base_sz));
                }
            }
            Event::HardBreak => {
                if let Some((ref mut code, _)) = in_code_block {
                    code.push('\n');
                } else {
                    cur_runs.push(TextRun::plain("\n", base_sz));
                }
            }
            Event::Rule => {
                flush_inline(
                    &mut cur_runs,
                    &mut blocks,
                    in_heading,
                    in_blockquote,
                    &mut pending_list_marker,
                );
                blocks.push(DocBlock::Rule);
            }
            Event::TaskListMarker(checked) => {
                pending_task = Some(checked);
            }
            _ => {}
        }
    }
    flush_inline(
        &mut cur_runs,
        &mut blocks,
        in_heading,
        in_blockquote,
        &mut pending_list_marker,
    );
    blocks
}

// =========================================================================
// HTML Tokenizer + Entity Decoder -> DocBlock
// =========================================================================

pub(crate) fn decode_html_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(rel_end) = s[i..].find(';') {
                if rel_end > 1 && rel_end <= 12 {
                    let entity = &s[i + 1..i + rel_end];
                    if let Some(ch) = decode_one_entity(entity) {
                        out.push(ch);
                        i += rel_end + 1;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn decode_one_entity(ent: &str) -> Option<char> {
    if let Some(num) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
        return u32::from_str_radix(num, 16).ok().and_then(char::from_u32);
    }
    if let Some(num) = ent.strip_prefix('#') {
        return num.parse::<u32>().ok().and_then(char::from_u32);
    }
    Some(match ent {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" | "#39" => '\'',
        "nbsp" => ' ',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201C}',
        "rdquo" => '\u{201D}',
        "hellip" => '\u{2026}',
        "copy" => '\u{00A9}',
        "reg" => '\u{00AE}',
        "trade" => '\u{2122}',
        "times" => '\u{00D7}',
        "divide" => '\u{00F7}',
        "plusmn" => '\u{00B1}',
        "deg" => '\u{00B0}',
        "euro" => '\u{20AC}',
        "pound" => '\u{00A3}',
        "yen" => '\u{00A5}',
        "bull" => '\u{2022}',
        "middot" => '\u{00B7}',
        "laquo" => '\u{00AB}',
        "raquo" => '\u{00BB}',
        "larr" => '\u{2190}',
        "rarr" => '\u{2192}',
        "uarr" => '\u{2191}',
        "darr" => '\u{2193}',
        _ => return None,
    })
}

fn parse_html_attr(tag_body: &str, attr_name: &str) -> Option<String> {
    let lower = tag_body.to_ascii_lowercase();
    let needle = format!("{attr_name}=");
    let pos = lower.find(&needle)?;
    let rest = tag_body[pos + needle.len()..].trim_start();
    if let Some(q) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
        let after = &rest[1..];
        let end = after.find(q)?;
        Some(decode_html_entities(&after[..end]))
    } else {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        Some(decode_html_entities(&rest[..end]))
    }
}

fn parse_html_blocks(html: &str, base_sz: f32) -> Vec<DocBlock> {
    let mut blocks: Vec<DocBlock> = Vec::new();
    let mut bold = 0usize;
    let mut italic = 0usize;
    let mut underline = 0usize;
    let mut strike = 0usize;
    let mut mono = 0usize;
    let mut in_pre = false;
    let mut in_blockquote = 0usize;
    let mut in_heading: Option<u8> = None;
    let mut link_stack: Vec<String> = Vec::new();
    let mut list_stack: Vec<(bool, u64)> = Vec::new();
    let mut pending_marker: Option<(String, usize)> = None;
    let mut cur_runs: Vec<TextRun> = Vec::new();
    let mut pre_buf = String::new();

    // Table state
    let mut in_table = false;
    let mut cur_headers: Vec<Vec<TextRun>> = Vec::new();
    let mut cur_rows: Vec<Vec<Vec<TextRun>>> = Vec::new();
    let mut cur_row: Vec<Vec<TextRun>> = Vec::new();
    let mut cur_row_has_th = false;

    let mut ignore_depth = 0usize;
    let mut ignore_tag = "";

    let flush = |runs: &mut Vec<TextRun>,
                 blocks: &mut Vec<DocBlock>,
                 heading: &mut Option<u8>,
                 quote: usize,
                 marker: &mut Option<(String, usize)>| {
        if let Some(lvl) = heading.take() {
            if !runs.is_empty() {
                blocks.push(DocBlock::Heading {
                    level: lvl,
                    runs: std::mem::take(runs),
                });
            }
        } else if let Some((m, d)) = marker.take() {
            blocks.push(DocBlock::ListItem {
                marker: m,
                depth: d,
                runs: std::mem::take(runs),
            });
        } else if !runs.is_empty() {
            let has_text = runs.iter().any(|r| !r.text.trim().is_empty());
            if has_text {
                blocks.push(DocBlock::Paragraph {
                    runs: std::mem::take(runs),
                    align: TextAlign::Left,
                    indent: if quote > 0 { 14.0 } else { 0.0 },
                    quote: quote > 0,
                });
            } else {
                runs.clear();
            }
        }
    };

    let mut i = 0usize;
    let bytes = html.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            // Comments <!-- ... -->
            if html[i..].starts_with("<!--") {
                if let Some(end) = html[i + 4..].find("-->") {
                    i += 4 + end + 3;
                    continue;
                }
            }
            if let Some(rel_end) = html[i..].find('>') {
                let raw_tag = html[i + 1..i + rel_end].trim();
                i += rel_end + 1;
                if raw_tag.is_empty() || raw_tag.starts_with('!') || raw_tag.starts_with('?') {
                    continue;
                }
                let closing = raw_tag.starts_with('/');
                let name_slice = raw_tag.trim_start_matches('/').trim_end_matches('/');
                let tag_name = name_slice
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();

                if ignore_depth > 0 {
                    if closing && tag_name == ignore_tag {
                        ignore_depth -= 1;
                    } else if !closing && tag_name == ignore_tag {
                        ignore_depth += 1;
                    }
                    continue;
                }
                if !closing
                    && matches!(
                        tag_name.as_str(),
                        "script" | "style" | "head" | "noscript" | "svg"
                    )
                {
                    if !raw_tag.ends_with('/') {
                        ignore_depth = 1;
                        ignore_tag = match tag_name.as_str() {
                            "script" => "script",
                            "style" => "style",
                            "head" => "head",
                            "noscript" => "noscript",
                            _ => "svg",
                        };
                    }
                    continue;
                }

                match tag_name.as_str() {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        let lvl = tag_name.as_bytes()[1] - b'0';
                        if !closing {
                            flush(
                                &mut cur_runs,
                                &mut blocks,
                                &mut in_heading,
                                in_blockquote,
                                &mut pending_marker,
                            );
                            in_heading = Some(lvl);
                        } else {
                            flush(
                                &mut cur_runs,
                                &mut blocks,
                                &mut in_heading,
                                in_blockquote,
                                &mut pending_marker,
                            );
                        }
                    }
                    "p" | "div" | "section" | "article" | "header" | "footer" | "main" => {
                        flush(
                            &mut cur_runs,
                            &mut blocks,
                            &mut in_heading,
                            in_blockquote,
                            &mut pending_marker,
                        );
                    }
                    "br" => {
                        if in_pre {
                            pre_buf.push('\n');
                        } else {
                            cur_runs.push(TextRun::plain("\n", base_sz));
                        }
                    }
                    "hr" => {
                        flush(
                            &mut cur_runs,
                            &mut blocks,
                            &mut in_heading,
                            in_blockquote,
                            &mut pending_marker,
                        );
                        blocks.push(DocBlock::Rule);
                    }
                    "blockquote" => {
                        flush(
                            &mut cur_runs,
                            &mut blocks,
                            &mut in_heading,
                            in_blockquote,
                            &mut pending_marker,
                        );
                        if !closing {
                            in_blockquote += 1;
                        } else {
                            in_blockquote = in_blockquote.saturating_sub(1);
                        }
                    }
                    "pre" => {
                        flush(
                            &mut cur_runs,
                            &mut blocks,
                            &mut in_heading,
                            in_blockquote,
                            &mut pending_marker,
                        );
                        if !closing {
                            in_pre = true;
                            pre_buf.clear();
                        } else {
                            in_pre = false;
                            blocks.push(DocBlock::CodeBlock {
                                code: std::mem::take(&mut pre_buf),
                                lang: None,
                            });
                        }
                    }
                    "b" | "strong" => {
                        if !closing {
                            bold += 1;
                        } else {
                            bold = bold.saturating_sub(1);
                        }
                    }
                    "i" | "em" => {
                        if !closing {
                            italic += 1;
                        } else {
                            italic = italic.saturating_sub(1);
                        }
                    }
                    "u" => {
                        if !closing {
                            underline += 1;
                        } else {
                            underline = underline.saturating_sub(1);
                        }
                    }
                    "s" | "del" | "strike" => {
                        if !closing {
                            strike += 1;
                        } else {
                            strike = strike.saturating_sub(1);
                        }
                    }
                    "code" | "kbd" | "tt" => {
                        if !in_pre {
                            if !closing {
                                mono += 1;
                            } else {
                                mono = mono.saturating_sub(1);
                            }
                        }
                    }
                    "a" => {
                        if !closing {
                            if let Some(href) = parse_html_attr(name_slice, "href") {
                                link_stack.push(href);
                            }
                        } else {
                            link_stack.pop();
                        }
                    }
                    "ul" | "ol" => {
                        flush(
                            &mut cur_runs,
                            &mut blocks,
                            &mut in_heading,
                            in_blockquote,
                            &mut pending_marker,
                        );
                        if !closing {
                            list_stack.push((tag_name == "ol", 1));
                        } else {
                            list_stack.pop();
                        }
                    }
                    "li" => {
                        if !closing {
                            flush(
                                &mut cur_runs,
                                &mut blocks,
                                &mut in_heading,
                                in_blockquote,
                                &mut pending_marker,
                            );
                            let depth = list_stack.len().saturating_sub(1);
                            let m = if let Some((ordered, num)) = list_stack.last_mut() {
                                if *ordered {
                                    let cur = *num;
                                    *num += 1;
                                    format!("{cur}.")
                                } else {
                                    "•".to_owned()
                                }
                            } else {
                                "•".to_owned()
                            };
                            pending_marker = Some((m, depth));
                        } else {
                            flush(
                                &mut cur_runs,
                                &mut blocks,
                                &mut in_heading,
                                in_blockquote,
                                &mut pending_marker,
                            );
                        }
                    }
                    "table" => {
                        flush(
                            &mut cur_runs,
                            &mut blocks,
                            &mut in_heading,
                            in_blockquote,
                            &mut pending_marker,
                        );
                        if !closing {
                            in_table = true;
                            cur_headers.clear();
                            cur_rows.clear();
                        } else {
                            in_table = false;
                            blocks.push(DocBlock::Table {
                                headers: std::mem::take(&mut cur_headers),
                                rows: std::mem::take(&mut cur_rows),
                            });
                        }
                    }
                    "tr" if in_table => {
                        if !closing {
                            cur_row.clear();
                            cur_row_has_th = false;
                        } else if !cur_row.is_empty() {
                            if cur_row_has_th && cur_headers.is_empty() {
                                cur_headers = std::mem::take(&mut cur_row);
                            } else {
                                cur_rows.push(std::mem::take(&mut cur_row));
                            }
                        }
                    }
                    "th" | "td" if in_table => {
                        if !closing {
                            cur_runs.clear();
                            if tag_name == "th" {
                                cur_row_has_th = true;
                            }
                        } else {
                            cur_row.push(std::mem::take(&mut cur_runs));
                        }
                    }
                    "img" if !closing => {
                        if let Some(src) = parse_html_attr(name_slice, "src") {
                            if src.starts_with("data:image/") {
                                if let Ok(img_bytes) = decode_base64(&src) {
                                    flush(
                                        &mut cur_runs,
                                        &mut blocks,
                                        &mut in_heading,
                                        in_blockquote,
                                        &mut pending_marker,
                                    );
                                    let alt = parse_html_attr(name_slice, "alt");
                                    blocks.push(DocBlock::Image {
                                        data: img_bytes,
                                        max_width: None,
                                        caption: alt,
                                    });
                                }
                            }
                        }
                    }
                    _ => {}
                }
                continue;
            }
        }

        let next_tag = html[i..].find('<').map(|p| i + p).unwrap_or(html.len());
        let raw_text = &html[i..next_tag];
        i = next_tag;
        if ignore_depth > 0 {
            continue;
        }
        let decoded = decode_html_entities(raw_text);
        if in_pre {
            pre_buf.push_str(&decoded);
        } else {
            let collapsed = collapse_html_ws(&decoded);
            if collapsed.is_empty() {
                continue;
            }
            if cur_runs.is_empty() && collapsed == " " {
                continue;
            }
            let link = link_stack.last().cloned();
            let has_link = link.is_some();
            cur_runs.push(TextRun {
                text: collapsed,
                style: TextStyle {
                    size: if mono > 0 {
                        (base_sz * 0.92).max(8.0)
                    } else {
                        base_sz
                    },
                    bold: bold > 0,
                    italic: italic > 0,
                    underline: underline > 0 || has_link,
                    strikeout: strike > 0,
                    mono: mono > 0,
                    color: if has_link {
                        [0.10, 0.35, 0.78]
                    } else {
                        [0.06, 0.09, 0.16]
                    },
                },
                link,
                code_bg: mono > 0,
            });
        }
    }

    flush(
        &mut cur_runs,
        &mut blocks,
        &mut in_heading,
        in_blockquote,
        &mut pending_marker,
    );
    blocks
}

fn collapse_html_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_ws = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

// =========================================================================
// OOXML (.docx) -> DocBlock via quick_xml
// =========================================================================

fn read_zip_entry_bounded(
    archive: &mut zip::ZipArchive<Cursor<&[u8]>>,
    name: &str,
    total_read: &mut usize,
) -> Result<Option<Vec<u8>>> {
    let Ok(mut f) = archive.by_name(name) else {
        return Ok(None);
    };
    let remaining = MAX_OOXML_BYTES.saturating_sub(*total_read);
    let mut buf = Vec::new();
    (&mut f)
        .take((remaining + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
    if buf.len() > remaining {
        return Err(ToolError::new(
            ErrorCode::TooLarge,
            "nội dung OOXML giải nén vượt giới hạn 32 MiB",
        ));
    }
    *total_read += buf.len();
    Ok(Some(buf))
}

fn parse_rels_xml(data: &[u8]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let s = String::from_utf8_lossy(data);
    let mut reader = quick_xml::Reader::from_str(&s);
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Empty(e)) | Ok(quick_xml::events::Event::Start(e)) => {
                if e.name().local_name().as_ref() == b"Relationship" {
                    let mut id = None;
                    let mut target = None;
                    for a in e.attributes().flatten() {
                        match a.key.as_ref() {
                            b"Id" => id = Some(a.unescape_value().unwrap_or_default().into_owned()),
                            b"Target" => {
                                target = Some(a.unescape_value().unwrap_or_default().into_owned())
                            }
                            _ => {}
                        }
                    }
                    if let (Some(i), Some(t)) = (id, target) {
                        map.insert(i, t);
                    }
                }
            }
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    map
}

fn attr_val(e: &quick_xml::events::BytesStart<'_>, key: &[u8]) -> Option<String> {
    for a in e.attributes().flatten() {
        if a.key.as_ref() == key
            || a.key.local_name().as_ref() == key.split(|&b| b == b':').next_back().unwrap_or(key)
        {
            return Some(a.unescape_value().unwrap_or_default().into_owned());
        }
    }
    None
}

fn parse_docx_blocks(data: &[u8], base_sz: f32) -> Result<(Vec<DocBlock>, usize)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(data))
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
    let mut total_read = 0usize;

    let doc_xml = read_zip_entry_bounded(&mut archive, "word/document.xml", &mut total_read)?
        .ok_or_else(|| ToolError::new(ErrorCode::DecodeError, "DOCX thiếu word/document.xml"))?;
    let rels = read_zip_entry_bounded(
        &mut archive,
        "word/_rels/document.xml.rels",
        &mut total_read,
    )?
    .map(|b| parse_rels_xml(&b))
    .unwrap_or_default();
    let style_headings = read_zip_entry_bounded(&mut archive, "word/styles.xml", &mut total_read)?
        .map(|b| parse_docx_styles(&b))
        .unwrap_or_default();

    let mut media_cache: HashMap<String, Vec<u8>> = HashMap::new();
    for target in rels.values() {
        let path = if target.starts_with("word/") {
            target.clone()
        } else {
            format!("word/{}", target.trim_start_matches("../"))
        };
        if path.contains("media/") && !media_cache.contains_key(target) {
            if let Ok(Some(bytes)) = read_zip_entry_bounded(&mut archive, &path, &mut total_read) {
                media_cache.insert(target.clone(), bytes);
            }
        }
    }

    let xml_str = String::from_utf8_lossy(&doc_xml);
    let mut reader = quick_xml::Reader::from_str(&xml_str);

    let mut blocks: Vec<DocBlock> = Vec::new();
    let mut char_count = 0usize;

    // Paragraph state
    let mut in_p = false;
    let mut heading_lvl: Option<u8> = None;
    let mut is_list = false;
    let mut list_lvl = 0usize;
    let mut align = TextAlign::Left;
    let mut p_runs: Vec<TextRun> = Vec::new();
    let mut p_images: Vec<Vec<u8>> = Vec::new();

    // Run state
    let mut in_r = false;
    let mut in_rpr = false;
    let mut in_t = false;
    let mut r_bold = false;
    let mut r_italic = false;
    let mut r_strike = false;
    let mut r_underline = false;
    let mut r_color = [0.06f32, 0.09, 0.16];
    let mut r_size = base_sz;
    let mut cur_link: Option<String> = None;

    // Table state
    let mut in_tbl = false;
    let mut tbl_rows: Vec<Vec<Vec<TextRun>>> = Vec::new();
    let mut cur_tr: Vec<Vec<TextRun>> = Vec::new();
    let mut in_tc = false;
    let mut tc_runs: Vec<TextRun> = Vec::new();

    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(e)) => {
                let name = e.name();
                match name.as_ref() {
                    b"w:tbl" => {
                        in_tbl = true;
                        tbl_rows.clear();
                    }
                    b"w:tr" if in_tbl => {
                        cur_tr.clear();
                    }
                    b"w:tc" if in_tbl => {
                        in_tc = true;
                        tc_runs.clear();
                    }
                    b"w:p" => {
                        in_p = true;
                        heading_lvl = None;
                        is_list = false;
                        list_lvl = 0;
                        align = TextAlign::Left;
                        p_runs.clear();
                        p_images.clear();
                    }
                    b"w:pStyle" if in_p => {
                        if let Some(val) = attr_val(&e, b"w:val") {
                            heading_lvl = style_headings
                                .get(&val)
                                .copied()
                                .or_else(|| parse_heading_style(&val));
                        }
                    }
                    b"w:numPr" if in_p => {
                        is_list = true;
                    }
                    b"w:ilvl" if in_p => {
                        if let Some(v) =
                            attr_val(&e, b"w:val").and_then(|s| s.parse::<usize>().ok())
                        {
                            list_lvl = v.min(4);
                        }
                    }
                    b"w:jc" if in_p => {
                        if let Some(v) = attr_val(&e, b"w:val") {
                            align = match v.as_str() {
                                "center" => TextAlign::Center,
                                "right" => TextAlign::Right,
                                _ => TextAlign::Left,
                            };
                        }
                    }
                    b"w:hyperlink" if in_p => {
                        if let Some(rid) = attr_val(&e, b"r:id") {
                            cur_link = rels.get(&rid).cloned();
                        }
                    }
                    b"w:r" if in_p => {
                        in_r = true;
                        r_bold = false;
                        r_italic = false;
                        r_strike = false;
                        r_underline = false;
                        r_color = [0.06, 0.09, 0.16];
                        r_size = base_sz;
                    }
                    b"w:rPr" if in_r => {
                        in_rpr = true;
                    }
                    b"w:b" if in_rpr => r_bold = attr_val(&e, b"w:val").as_deref() != Some("0"),
                    b"w:i" if in_rpr => r_italic = attr_val(&e, b"w:val").as_deref() != Some("0"),
                    b"w:strike" if in_rpr => {
                        r_strike = attr_val(&e, b"w:val").as_deref() != Some("0")
                    }
                    b"w:u" if in_rpr => {
                        r_underline = attr_val(&e, b"w:val").as_deref() != Some("none")
                    }
                    b"w:color" if in_rpr => {
                        if let Some(v) = attr_val(&e, b"w:val") {
                            if v != "auto" && v.len() == 6 {
                                r_color = parse_hex_color(&format!("#{v}"), r_color);
                            }
                        }
                    }
                    b"w:sz" if in_rpr => {
                        if let Some(hp) = attr_val(&e, b"w:val").and_then(|s| s.parse::<f32>().ok())
                        {
                            r_size = (hp * 0.5).clamp(7.0, 48.0);
                        }
                    }
                    b"w:t" | b"w:delText" if in_r => {
                        in_t = true;
                    }
                    b"a:blip" => {
                        if let Some(rid) = attr_val(&e, b"r:embed") {
                            if let Some(target) = rels.get(&rid) {
                                if let Some(bytes) = media_cache.get(target) {
                                    p_images.push(bytes.clone());
                                }
                            }
                        }
                    }
                    b"w:br" if in_r => {
                        if attr_val(&e, b"w:type").as_deref() == Some("page") {
                            blocks.push(DocBlock::PageBreak);
                        } else {
                            p_runs.push(TextRun::plain("\n", r_size));
                        }
                    }
                    _ => {}
                }
            }
            Ok(quick_xml::events::Event::Empty(e)) => match e.name().as_ref() {
                b"w:pStyle" if in_p => {
                    if let Some(val) = attr_val(&e, b"w:val") {
                        heading_lvl = style_headings
                            .get(&val)
                            .copied()
                            .or_else(|| parse_heading_style(&val));
                    }
                }
                b"w:ilvl" if in_p => {
                    if let Some(v) = attr_val(&e, b"w:val").and_then(|s| s.parse::<usize>().ok()) {
                        list_lvl = v.min(4);
                    }
                }
                b"w:jc" if in_p => {
                    if let Some(v) = attr_val(&e, b"w:val") {
                        align = match v.as_str() {
                            "center" => TextAlign::Center,
                            "right" => TextAlign::Right,
                            _ => TextAlign::Left,
                        };
                    }
                }
                b"w:b" if in_rpr => r_bold = attr_val(&e, b"w:val").as_deref() != Some("0"),
                b"w:i" if in_rpr => r_italic = attr_val(&e, b"w:val").as_deref() != Some("0"),
                b"w:strike" if in_rpr => r_strike = attr_val(&e, b"w:val").as_deref() != Some("0"),
                b"w:u" if in_rpr => r_underline = attr_val(&e, b"w:val").as_deref() != Some("none"),
                b"w:color" if in_rpr => {
                    if let Some(v) = attr_val(&e, b"w:val") {
                        if v != "auto" && v.len() == 6 {
                            r_color = parse_hex_color(&format!("#{v}"), r_color);
                        }
                    }
                }
                b"w:sz" if in_rpr => {
                    if let Some(hp) = attr_val(&e, b"w:val").and_then(|s| s.parse::<f32>().ok()) {
                        r_size = (hp * 0.5).clamp(7.0, 48.0);
                    }
                }
                b"w:tab" if in_r => p_runs.push(TextRun::plain("    ", r_size)),
                b"w:br" if in_r => {
                    if attr_val(&e, b"w:type").as_deref() == Some("page") {
                        blocks.push(DocBlock::PageBreak);
                    } else {
                        p_runs.push(TextRun::plain("\n", r_size));
                    }
                }
                b"a:blip" => {
                    if let Some(rid) = attr_val(&e, b"r:embed") {
                        if let Some(target) = rels.get(&rid) {
                            if let Some(bytes) = media_cache.get(target) {
                                p_images.push(bytes.clone());
                            }
                        }
                    }
                }
                _ => {}
            },
            Ok(quick_xml::events::Event::Text(t)) if in_t => {
                let s = t.unescape().unwrap_or_default().into_owned();
                if !s.is_empty() {
                    char_count += s.chars().count();
                    let link = cur_link.clone();
                    let has_link = link.is_some();
                    p_runs.push(TextRun {
                        text: s,
                        style: TextStyle {
                            size: r_size,
                            bold: r_bold,
                            italic: r_italic,
                            strikeout: r_strike,
                            underline: r_underline || has_link,
                            color: if has_link {
                                [0.10, 0.35, 0.78]
                            } else {
                                r_color
                            },
                            ..TextStyle::default()
                        },
                        link,
                        code_bg: false,
                    });
                }
            }
            Ok(quick_xml::events::Event::End(e)) => match e.name().as_ref() {
                b"w:t" | b"w:delText" => in_t = false,
                b"w:rPr" => in_rpr = false,
                b"w:r" => in_r = false,
                b"w:hyperlink" => cur_link = None,
                b"w:p" => {
                    in_p = false;
                    if in_tc {
                        if !tc_runs.is_empty() && !p_runs.is_empty() {
                            tc_runs.push(TextRun::plain("\n", base_sz));
                        }
                        tc_runs.extend(std::mem::take(&mut p_runs));
                    } else {
                        if let Some(lvl) = heading_lvl.take() {
                            if !p_runs.is_empty() {
                                blocks.push(DocBlock::Heading {
                                    level: lvl,
                                    runs: std::mem::take(&mut p_runs),
                                });
                            }
                        } else if is_list && !p_runs.is_empty() {
                            blocks.push(DocBlock::ListItem {
                                marker: "•".to_owned(),
                                depth: list_lvl,
                                runs: std::mem::take(&mut p_runs),
                            });
                        } else {
                            blocks.push(DocBlock::Paragraph {
                                runs: std::mem::take(&mut p_runs),
                                align,
                                indent: 0.0,
                                quote: false,
                            });
                        }
                        for img_bytes in std::mem::take(&mut p_images) {
                            blocks.push(DocBlock::Image {
                                data: img_bytes,
                                max_width: None,
                                caption: None,
                            });
                        }
                    }
                }
                b"w:tc" if in_tbl => {
                    in_tc = false;
                    cur_tr.push(std::mem::take(&mut tc_runs));
                }
                b"w:tr" if in_tbl => {
                    tbl_rows.push(std::mem::take(&mut cur_tr));
                }
                b"w:tbl" if in_tbl => {
                    in_tbl = false;
                    let mut rows_iter = std::mem::take(&mut tbl_rows).into_iter();
                    let headers = rows_iter.next().unwrap_or_default();
                    let rows: Vec<_> = rows_iter.collect();
                    blocks.push(DocBlock::Table { headers, rows });
                }
                _ => {}
            },
            Ok(quick_xml::events::Event::Eof) => break,
            Err(e) => return Err(ToolError::new(ErrorCode::DecodeError, e.to_string())),
            _ => {}
        }
    }
    Ok((blocks, char_count))
}

fn parse_docx_styles(data: &[u8]) -> HashMap<String, u8> {
    let mut map = HashMap::new();
    let s = String::from_utf8_lossy(data);
    let mut reader = quick_xml::Reader::from_str(&s);
    let mut cur_id: Option<String> = None;
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(e)) => {
                if e.name().as_ref() == b"w:style" {
                    cur_id = attr_val(&e, b"w:styleId");
                } else if e.name().as_ref() == b"w:name" {
                    if let (Some(id), Some(name)) = (&cur_id, attr_val(&e, b"w:val")) {
                        if let Some(lvl) = parse_heading_style(&name) {
                            map.insert(id.clone(), lvl);
                        }
                    }
                }
            }
            Ok(quick_xml::events::Event::Empty(e)) => {
                if e.name().as_ref() == b"w:name" {
                    if let (Some(id), Some(name)) = (&cur_id, attr_val(&e, b"w:val")) {
                        if let Some(lvl) = parse_heading_style(&name) {
                            map.insert(id.clone(), lvl);
                        }
                    }
                }
            }
            Ok(quick_xml::events::Event::End(e)) => {
                if e.name().as_ref() == b"w:style" {
                    cur_id = None;
                }
            }
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    map
}

fn parse_heading_style(val: &str) -> Option<u8> {
    let lower = val.to_ascii_lowercase();
    if lower == "title" || lower == "heading1" || lower == "heading 1" {
        Some(1)
    } else if lower == "subtitle" || lower == "heading2" || lower == "heading 2" {
        Some(2)
    } else if lower == "heading3" || lower == "heading 3" {
        Some(3)
    } else if lower == "heading4" || lower == "heading 4" {
        Some(4)
    } else if lower == "heading5" || lower == "heading 5" {
        Some(5)
    } else if lower == "heading6" || lower == "heading 6" {
        Some(6)
    } else {
        None
    }
}

// =========================================================================
// OOXML (.pptx) -> Multi-page Slide PDF via quick_xml
// =========================================================================

fn natural_slide_num(name: &str) -> u32 {
    name.trim_start_matches("ppt/slides/slide")
        .trim_end_matches(".xml")
        .parse::<u32>()
        .unwrap_or(u32::MAX)
}

fn pptx_to_pdf(data: &[u8]) -> Result<ToolOutput> {
    let mut archive = zip::ZipArchive::new(Cursor::new(data))
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
    let mut total_read = 0usize;

    // 1. Read slide size from ppt/presentation.xml (default 16:9 960x540 pt).
    let (slide_w, slide_h, ordered_slides) = read_pptx_presentation(&mut archive, &mut total_read)?;

    let mut slide_paths = ordered_slides;
    if slide_paths.is_empty() {
        let mut found: Vec<String> = (0..archive.len())
            .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_owned()))
            .filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))
            .collect();
        found.sort_by_key(|n| natural_slide_num(n));
        slide_paths = found;
    }
    if slide_paths.is_empty() {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "PPTX không có slide nào",
        ));
    }

    let (mut doc, pages_root, _) = new_pdf()?;
    let mut fonts = PdfFontContext::new();
    let mut page_ids = Vec::with_capacity(slide_paths.len());
    let mut total_chars = 0usize;
    let mut img_counter = 0usize;

    struct SlideOps {
        ops: String,
        xobjs: Vec<(String, ObjectId)>,
        used_sans: bool,
    }
    let mut rendered_slides: Vec<SlideOps> = Vec::with_capacity(slide_paths.len());

    for slide_path in &slide_paths {
        let Some(slide_xml) = read_zip_entry_bounded(&mut archive, slide_path, &mut total_read)?
        else {
            continue;
        };
        let fname = slide_path.rsplit('/').next().unwrap_or("slide1.xml");
        let rel_path = format!("ppt/slides/_rels/{fname}.rels");
        let rels = read_zip_entry_bounded(&mut archive, &rel_path, &mut total_read)?
            .map(|b| parse_rels_xml(&b))
            .unwrap_or_default();

        let slide_data = parse_pptx_slide(&slide_xml, slide_w, slide_h);
        let mut ops = String::new();
        let mut xobjs = Vec::new();
        let mut used_sans = false;

        if let Some([r, g, b]) = slide_data.bg_color {
            ops.push_str(&format!(
                "q {r:.3} {g:.3} {b:.3} rg 0 0 {slide_w:.2} {slide_h:.2} re f Q\n"
            ));
        }

        // Render pictures with positioning.
        for pic in &slide_data.pics {
            if let Some(target) = rels.get(&pic.embed_rid) {
                let media_path = format!("ppt/{}", target.trim_start_matches("../"));
                if let Ok(Some(img_bytes)) =
                    read_zip_entry_bounded(&mut archive, &media_path, &mut total_read)
                {
                    if let Ok(img) = ::image::load_from_memory(&img_bytes) {
                        if let Ok(img_id) = embed_dynamic_image(&mut doc, &img, 88) {
                            let xname = format!("SImg{img_counter}");
                            img_counter += 1;
                            let (px, py, pw, ph) =
                                pic.rect
                                    .unwrap_or((36.0, 36.0, slide_w - 72.0, slide_h - 72.0));
                            let pdf_y = slide_h - py - ph;
                            ops.push_str(&format!(
                                "q {pw:.2} 0 0 {ph:.2} {px:.2} {pdf_y:.2} cm /{xname} Do Q\n"
                            ));
                            xobjs.push((xname, img_id));
                        }
                    }
                }
            }
        }

        // Render text shapes.
        let mut flow_y = slide_h - 48.0;
        for shape in &slide_data.shapes {
            let (sx, sy_top, sw, sh) =
                shape
                    .rect
                    .unwrap_or((48.0, slide_h - flow_y, slide_w - 96.0, 200.0));
            if let Some([fr, fg, fb]) = shape.fill {
                let pdf_y = slide_h - sy_top - sh;
                ops.push_str(&format!(
                    "q {fr:.3} {fg:.3} {fb:.3} rg {sx:.2} {pdf_y:.2} {sw:.2} {sh:.2} re f Q\n"
                ));
            }
            let mut cur_y = slide_h - sy_top - 6.0;
            for para in &shape.paragraphs {
                let full_text: String = para.runs.iter().map(|r| r.text.as_str()).collect();
                total_chars += full_text.chars().count();
                if full_text.trim().is_empty() {
                    cur_y -= 10.0;
                    continue;
                }
                let base_r = para
                    .runs
                    .first()
                    .cloned()
                    .unwrap_or(TextRun::plain("", 16.0));
                let sz = base_r.style.size;
                let step = sz * 1.32;
                let prefix = if para.bullet { "• " } else { "" };
                let line_text = format!("{prefix}{full_text}");
                let wrapped = fonts.wrap_text(&line_text, (sw - 12.0).max(24.0), sz, false, false);
                for wline in wrapped {
                    let draw_y = cur_y - sz * 0.85;
                    if draw_y < 12.0 {
                        break;
                    }
                    let tx = match para.align {
                        TextAlign::Center => sx + sw * 0.5,
                        TextAlign::Right => sx + sw - 6.0,
                        TextAlign::Left => sx + 6.0,
                    };
                    let dops = fonts.draw_text_ops(
                        "FOmniSans",
                        &wline,
                        tx,
                        draw_y,
                        &base_r.style,
                        para.align,
                        0.0,
                    );
                    ops.push_str(&dops);
                    used_sans = true;
                    cur_y -= step;
                }
                cur_y -= 4.0;
            }
            if shape.rect.is_none() {
                flow_y = cur_y - 10.0;
            }
        }

        rendered_slides.push(SlideOps {
            ops,
            xobjs,
            used_sans,
        });
    }

    let sans_id = if fonts.has_sans() {
        Some(fonts.embed_sans(&mut doc)?)
    } else {
        None
    };

    for s in rendered_slides {
        let mut res = lopdf::Dictionary::new();
        if s.used_sans {
            if let Some(fid) = sans_id {
                res.set("Font", dictionary! { "FOmniSans" => fid });
            }
        }
        if !s.xobjs.is_empty() {
            let mut xo = lopdf::Dictionary::new();
            for (n, id) in s.xobjs {
                xo.set(n.as_bytes(), Object::Reference(id));
            }
            res.set("XObject", Object::Dictionary(xo));
        }
        let mut cs = Stream::new(dictionary! {}, s.ops.into_bytes());
        let _ = cs.compress();
        let cid = doc.add_object(cs);
        page_ids.push(doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_root,
            "MediaBox" => vec![0.into(), 0.into(), Object::Real(slide_w), Object::Real(slide_h)],
            "Resources" => Object::Dictionary(res),
            "Contents" => cid,
        }));
    }

    let pages = page_ids.len();
    append_imported(&mut doc, pages_root, &page_ids);
    let bytes = save(&mut doc)?;
    Ok(ToolOutput {
        result: json!({"chars": total_chars, "pages": pages, "slides": pages}),
        artifacts: vec![Artifact::new("converted.pdf", "application/pdf", bytes)],
        warnings: vec![],
    })
}

fn read_pptx_presentation(
    archive: &mut zip::ZipArchive<Cursor<&[u8]>>,
    total_read: &mut usize,
) -> Result<(f32, f32, Vec<String>)> {
    let mut w = 960.0f32;
    let mut h = 540.0f32;
    let mut slide_paths = Vec::new();
    let Some(pres_xml) = read_zip_entry_bounded(archive, "ppt/presentation.xml", total_read)?
    else {
        return Ok((w, h, slide_paths));
    };
    let rels = read_zip_entry_bounded(archive, "ppt/_rels/presentation.xml.rels", total_read)?
        .map(|b| parse_rels_xml(&b))
        .unwrap_or_default();
    let s = String::from_utf8_lossy(&pres_xml);
    let mut reader = quick_xml::Reader::from_str(&s);
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Empty(e)) | Ok(quick_xml::events::Event::Start(e)) => {
                match e.name().as_ref() {
                    b"p:sldSz" => {
                        if let (Some(cx), Some(cy)) = (
                            attr_val(&e, b"cx").and_then(|v| v.parse::<f32>().ok()),
                            attr_val(&e, b"cy").and_then(|v| v.parse::<f32>().ok()),
                        ) {
                            w = (cx / 12700.0).clamp(144.0, 4000.0);
                            h = (cy / 12700.0).clamp(144.0, 4000.0);
                        }
                    }
                    b"p:sldId" => {
                        if let Some(rid) = attr_val(&e, b"r:id") {
                            if let Some(target) = rels.get(&rid) {
                                let p = if target.starts_with("ppt/") {
                                    target.clone()
                                } else {
                                    format!("ppt/{}", target.trim_start_matches('/'))
                                };
                                slide_paths.push(p);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    Ok((w, h, slide_paths))
}

struct PptxPara {
    runs: Vec<TextRun>,
    bullet: bool,
    align: TextAlign,
}

struct PptxShape {
    rect: Option<(f32, f32, f32, f32)>,
    fill: Option<[f32; 3]>,
    paragraphs: Vec<PptxPara>,
}

struct PptxPic {
    embed_rid: String,
    rect: Option<(f32, f32, f32, f32)>,
}

struct PptxSlideData {
    bg_color: Option<[f32; 3]>,
    shapes: Vec<PptxShape>,
    pics: Vec<PptxPic>,
}

fn parse_pptx_slide(xml: &[u8], _slide_w: f32, _slide_h: f32) -> PptxSlideData {
    let s = String::from_utf8_lossy(xml);
    let mut reader = quick_xml::Reader::from_str(&s);
    let mut bg_color = None;
    let mut shapes = Vec::new();
    let mut pics = Vec::new();

    let mut in_bg = false;
    let mut in_sp = false;
    let mut in_pic = false;
    let mut in_tbl = false;
    let mut in_xfrm = false;
    let mut xfrm_rect: Option<(f32, f32, f32, f32)> = None;
    let mut sp_fill: Option<[f32; 3]> = None;
    let mut sp_paras: Vec<PptxPara> = Vec::new();
    let mut tbl_row_cells: Vec<String> = Vec::new();
    let mut tbl_cell_buf = String::new();
    let mut in_tc = false;
    let mut cur_para: Option<PptxPara> = None;
    let mut in_r = false;
    let mut in_t = false;
    let mut r_bold = false;
    let mut r_italic = false;
    let mut r_sz = 18.0f32;
    let mut r_color = [0.08f32, 0.10, 0.16];
    let mut pic_rid: Option<String> = None;

    let mut x_off = 0.0f32;
    let mut y_off = 0.0f32;

    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(e)) => match e.name().as_ref() {
                b"p:bg" => in_bg = true,
                b"p:sp" => {
                    in_sp = true;
                    xfrm_rect = None;
                    sp_fill = None;
                    sp_paras.clear();
                }
                b"a:tbl" => {
                    in_tbl = true;
                    sp_paras.clear();
                }
                b"a:tr" if in_tbl => {
                    tbl_row_cells.clear();
                }
                b"a:tc" if in_tbl => {
                    in_tc = true;
                    tbl_cell_buf.clear();
                }
                b"p:pic" => {
                    in_pic = true;
                    xfrm_rect = None;
                    pic_rid = None;
                }
                b"a:xfrm" if in_sp || in_pic => {
                    in_xfrm = true;
                }
                b"a:off" if in_xfrm => {
                    x_off = attr_val(&e, b"x")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0)
                        / 12700.0;
                    y_off = attr_val(&e, b"y")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0)
                        / 12700.0;
                }
                b"a:ext" if in_xfrm => {
                    let w = attr_val(&e, b"cx")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0)
                        / 12700.0;
                    let h = attr_val(&e, b"cy")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0)
                        / 12700.0;
                    if w > 1.0 && h > 1.0 {
                        xfrm_rect = Some((x_off, y_off, w, h));
                    }
                }
                b"a:srgbClr" => {
                    if let Some(hex) = attr_val(&e, b"val") {
                        if hex.len() == 6 {
                            let c = parse_hex_color(&format!("#{hex}"), [0.0, 0.0, 0.0]);
                            if in_bg {
                                bg_color = Some(c);
                            } else if in_r {
                                r_color = c;
                            } else if in_sp && cur_para.is_none() {
                                sp_fill = Some(c);
                            }
                        }
                    }
                }
                b"a:p" if in_sp => {
                    cur_para = Some(PptxPara {
                        runs: Vec::new(),
                        bullet: false,
                        align: TextAlign::Left,
                    });
                }
                b"a:pPr" => {
                    if let Some(ref mut p) = cur_para {
                        if let Some(al) = attr_val(&e, b"algn") {
                            p.align = match al.as_str() {
                                "ctr" => TextAlign::Center,
                                "r" => TextAlign::Right,
                                _ => TextAlign::Left,
                            };
                        }
                    }
                }
                b"a:buChar" | b"a:buAutoNum" => {
                    if let Some(ref mut p) = cur_para {
                        p.bullet = true;
                    }
                }
                b"a:r" if cur_para.is_some() => {
                    in_r = true;
                    r_bold = false;
                    r_italic = false;
                    r_sz = 18.0;
                    r_color = [0.08, 0.10, 0.16];
                }
                b"a:rPr" if in_r => {
                    r_bold = attr_val(&e, b"b").as_deref() == Some("1");
                    r_italic = attr_val(&e, b"i").as_deref() == Some("1");
                    if let Some(sz) = attr_val(&e, b"sz").and_then(|v| v.parse::<f32>().ok()) {
                        r_sz = (sz / 100.0).clamp(8.0, 72.0);
                    }
                }
                b"a:t" if in_r || in_tc => in_t = true,
                b"a:blip" if in_pic => {
                    pic_rid = attr_val(&e, b"r:embed");
                }
                _ => {}
            },
            Ok(quick_xml::events::Event::Empty(e)) => match e.name().as_ref() {
                b"a:off" if in_xfrm => {
                    x_off = attr_val(&e, b"x")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0)
                        / 12700.0;
                    y_off = attr_val(&e, b"y")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0)
                        / 12700.0;
                }
                b"a:ext" if in_xfrm => {
                    let w = attr_val(&e, b"cx")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0)
                        / 12700.0;
                    let h = attr_val(&e, b"cy")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.0)
                        / 12700.0;
                    if w > 1.0 && h > 1.0 {
                        xfrm_rect = Some((x_off, y_off, w, h));
                    }
                }
                b"a:srgbClr" => {
                    if let Some(hex) = attr_val(&e, b"val") {
                        if hex.len() == 6 {
                            let c = parse_hex_color(&format!("#{hex}"), [0.0, 0.0, 0.0]);
                            if in_bg {
                                bg_color = Some(c);
                            } else if in_r {
                                r_color = c;
                            } else if in_sp && cur_para.is_none() {
                                sp_fill = Some(c);
                            }
                        }
                    }
                }
                b"a:pPr" => {
                    if let Some(ref mut p) = cur_para {
                        if let Some(al) = attr_val(&e, b"algn") {
                            p.align = match al.as_str() {
                                "ctr" => TextAlign::Center,
                                "r" => TextAlign::Right,
                                _ => TextAlign::Left,
                            };
                        }
                    }
                }
                b"a:buChar" | b"a:buAutoNum" => {
                    if let Some(ref mut p) = cur_para {
                        p.bullet = true;
                    }
                }
                b"a:rPr" if in_r => {
                    r_bold = attr_val(&e, b"b").as_deref() == Some("1");
                    r_italic = attr_val(&e, b"i").as_deref() == Some("1");
                    if let Some(sz) = attr_val(&e, b"sz").and_then(|v| v.parse::<f32>().ok()) {
                        r_sz = (sz / 100.0).clamp(8.0, 72.0);
                    }
                }
                b"a:blip" if in_pic => {
                    pic_rid = attr_val(&e, b"r:embed");
                }
                _ => {}
            },
            Ok(quick_xml::events::Event::Text(t)) if in_t => {
                let s = t.unescape().unwrap_or_default().into_owned();
                if in_tc {
                    tbl_cell_buf.push_str(&s);
                } else if let Some(ref mut p) = cur_para {
                    if !s.is_empty() {
                        p.runs.push(TextRun {
                            text: s,
                            style: TextStyle {
                                size: r_sz,
                                bold: r_bold,
                                italic: r_italic,
                                color: r_color,
                                ..TextStyle::default()
                            },
                            link: None,
                            code_bg: false,
                        });
                    }
                }
            }
            Ok(quick_xml::events::Event::End(e)) => match e.name().as_ref() {
                b"p:bg" => in_bg = false,
                b"a:xfrm" => in_xfrm = false,
                b"a:t" => in_t = false,
                b"a:r" => in_r = false,
                b"a:tc" if in_tbl => {
                    in_tc = false;
                    tbl_row_cells.push(std::mem::take(&mut tbl_cell_buf).trim().to_owned());
                }
                b"a:tr" if in_tbl => {
                    let row_line = tbl_row_cells.join("  |  ");
                    if !row_line.trim().is_empty() {
                        sp_paras.push(PptxPara {
                            runs: vec![TextRun::plain(row_line, 13.0)],
                            bullet: false,
                            align: TextAlign::Left,
                        });
                    }
                }
                b"a:tbl" => {
                    in_tbl = false;
                    if !sp_paras.is_empty() {
                        shapes.push(PptxShape {
                            rect: None,
                            fill: None,
                            paragraphs: std::mem::take(&mut sp_paras),
                        });
                    }
                }
                b"a:p" => {
                    if let Some(p) = cur_para.take() {
                        sp_paras.push(p);
                    }
                }
                b"p:sp" => {
                    in_sp = false;
                    if !sp_paras.is_empty() {
                        shapes.push(PptxShape {
                            rect: xfrm_rect.take(),
                            fill: sp_fill.take(),
                            paragraphs: std::mem::take(&mut sp_paras),
                        });
                    }
                }
                b"p:pic" => {
                    in_pic = false;
                    if let Some(rid) = pic_rid.take() {
                        pics.push(PptxPic {
                            embed_rid: rid,
                            rect: xfrm_rect.take(),
                        });
                    }
                }
                _ => {}
            },
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    PptxSlideData {
        bg_color,
        shapes,
        pics,
    }
}

// =========================================================================
// anh-sang-pdf: Direct DCTDecode JPEG passthrough + EXIF orientation + SMask
// =========================================================================

fn read_exif_orientation(bytes: &[u8]) -> u32 {
    let Ok(exif_data) = exif::Reader::new().read_from_container(&mut Cursor::new(bytes)) else {
        return 1;
    };
    exif_data
        .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .unwrap_or(1)
}

fn apply_exif_orientation(img: ::image::DynamicImage, orientation: u32) -> ::image::DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

fn apply_manual_rotate(img: ::image::DynamicImage, deg: i64) -> ::image::DynamicImage {
    match deg.rem_euclid(360) {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    }
}

fn images_input_to_pdf(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let files = input
        .get("files")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let items: Vec<Value> = if !files.is_empty() {
        files
    } else if input.get("file_base64").is_some()
        || input.get("data_uri").is_some()
        || input.get("path").is_some()
        || input.get("file").is_some()
    {
        vec![input.clone()]
    } else {
        return Err(ToolError::field("files", "cần ít nhất một ảnh"));
    };

    let paper = str_field(input, &["paper_size", "size", "paper"]).unwrap_or("A4");
    let orient = str_field(input, &["orientation"]).unwrap_or("auto");
    let margin = f64_or(input, "margin", 18.0).clamp(0.0, 200.0) as f32;
    let compression = str_field(input, &["compression"]).unwrap_or("none");
    let quality = match compression {
        "high" | "strong" => 62u8,
        "medium" | "balanced" => 78u8,
        _ => u64_or(input, "quality", 90).clamp(20, 100) as u8,
    };
    let force_recompress = compression != "none" || input.get("quality").is_some();

    let (mut doc, pages_root, _) = new_pdf()?;
    let mut kids = Vec::with_capacity(items.len());
    let mut passthrough_count = 0usize;

    for item in &items {
        let raw_bytes = bytes(item, opts)?;
        let manual_rot = item.get("rotate").and_then(Value::as_i64).unwrap_or(0);
        let exif_ori = read_exif_orientation(&raw_bytes);

        let is_jpeg = raw_bytes.starts_with(&[0xFF, 0xD8, 0xFF]);
        let can_passthrough =
            is_jpeg && exif_ori == 1 && manual_rot.rem_euclid(360) == 0 && !force_recompress;

        let (img_id, iw, ih) = if can_passthrough {
            // Check header dimensions + color type (only passthrough RGB/Grayscale JPEGs cleanly).
            let decoded = ::image::load_from_memory(&raw_bytes)
                .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
            let cs = match decoded.color() {
                ::image::ColorType::L8 | ::image::ColorType::L16 => "DeviceGray",
                ::image::ColorType::Rgb8 | ::image::ColorType::Rgb16 => "DeviceRGB",
                _ => "",
            };
            if !cs.is_empty() {
                passthrough_count += 1;
                let (w, h) = (decoded.width().max(1), decoded.height().max(1));
                let st = Stream::new(
                    dictionary! {
                        "Type" => "XObject",
                        "Subtype" => "Image",
                        "Width" => w as i64,
                        "Height" => h as i64,
                        "ColorSpace" => cs,
                        "BitsPerComponent" => 8,
                        "Filter" => "DCTDecode",
                    },
                    raw_bytes,
                );
                (doc.add_object(st), w, h)
            } else {
                let id = embed_dynamic_image(&mut doc, &decoded, quality)?;
                (id, decoded.width().max(1), decoded.height().max(1))
            }
        } else {
            let mut img = ::image::load_from_memory(&raw_bytes)
                .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
            img = apply_exif_orientation(img, exif_ori);
            img = apply_manual_rotate(img, manual_rot);
            let (w, h) = (img.width().max(1), img.height().max(1));
            let id = embed_dynamic_image(&mut doc, &img, quality)?;
            (id, w, h)
        };

        let (pw, ph) = if matches!(
            paper.to_ascii_lowercase().as_str(),
            "fit" | "match" | "image" | "auto"
        ) {
            (iw as f32, ih as f32)
        } else {
            let (bw, bh) = paper_size_pts(paper).unwrap_or((595.28, 841.89));
            match orient {
                "landscape" => (bw.max(bh), bw.min(bh)),
                "portrait" => (bw.min(bh), bw.max(bh)),
                _ => {
                    if iw > ih {
                        (bw.max(bh), bw.min(bh))
                    } else {
                        (bw.min(bh), bw.max(bh))
                    }
                }
            }
        };

        let eff_margin = if matches!(
            paper.to_ascii_lowercase().as_str(),
            "fit" | "match" | "image" | "auto"
        ) {
            0.0
        } else {
            margin.min(pw * 0.4).min(ph * 0.4)
        };
        let avail_w = (pw - 2.0 * eff_margin).max(1.0);
        let avail_h = (ph - 2.0 * eff_margin).max(1.0);
        let scale = (avail_w / iw as f32).min(avail_h / ih as f32);
        let dw = iw as f32 * scale;
        let dh = ih as f32 * scale;
        let dx = (pw - dw) * 0.5;
        let dy = (ph - dh) * 0.5;

        let content = format!("q {dw:.3} 0 0 {dh:.3} {dx:.3} {dy:.3} cm /Im0 Do Q\n");
        let mut cs = Stream::new(dictionary! {}, content.into_bytes());
        let _ = cs.compress();
        let cid = doc.add_object(cs);
        let pid = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_root,
            "MediaBox" => vec![0.into(), 0.into(), Object::Real(pw), Object::Real(ph)],
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => img_id } },
            "Contents" => cid,
        });
        kids.push(pid);
    }

    let count = kids.len();
    append_imported(&mut doc, pages_root, &kids);
    let pdf_bytes = save(&mut doc)?;
    Ok(ToolOutput {
        result: json!({
            "pages": count,
            "jpeg_passthrough": passthrough_count,
            "paper_size": paper,
        }),
        artifacts: vec![Artifact::new("images.pdf", "application/pdf", pdf_bytes)],
        warnings: vec![],
    })
}

#[allow(unused)]
fn _unused_create_refs() {
    let _ = (page_numbers, BTreeMap::<u32, ObjectId>::new());
}
