//! TrueType Unicode font embedding (`CIDFontType2` + `Identity-H` + `ToUnicode`),
//! text measurement/wrapping, ExtGState opacity, and CMap-aware text extraction.

use crate::common::{MONO_TTF, NOTO_SANS_TTF};
use lopdf::{dictionary, Document, Object, ObjectId, Stream, StringFormat};
use omni_utility_core::{ErrorCode, Result, ToolError};
use std::collections::{BTreeMap, HashMap};
use ttf_parser::{Face, GlyphId};
use unicode_normalization::UnicodeNormalization as _;

use super::{deref_dict, merged_page_resources};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub(crate) struct TextStyle {
    pub size: f32,
    pub color: [f32; 3],
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikeout: bool,
    pub mono: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: 11.0,
            color: [0.06, 0.09, 0.16],
            bold: false,
            italic: false,
            underline: false,
            strikeout: false,
            mono: false,
        }
    }
}

pub(crate) struct PdfFontContext {
    sans_face: Option<Face<'static>>,
    mono_face: Option<Face<'static>>,
    used_sans: BTreeMap<u16, char>,
    used_mono: BTreeMap<u16, char>,
}

impl PdfFontContext {
    pub fn new() -> Self {
        Self {
            sans_face: Face::parse(NOTO_SANS_TTF, 0).ok(),
            mono_face: Face::parse(MONO_TTF, 0).ok(),
            used_sans: BTreeMap::new(),
            used_mono: BTreeMap::new(),
        }
    }

    pub fn has_used_glyphs(&self) -> bool {
        !self.used_sans.is_empty() || !self.used_mono.is_empty()
    }

    pub fn has_sans(&self) -> bool {
        !self.used_sans.is_empty()
    }

    pub fn has_mono(&self) -> bool {
        !self.used_mono.is_empty()
    }

    fn face(&self, mono: bool) -> Option<&Face<'static>> {
        if mono {
            self.mono_face.as_ref().or(self.sans_face.as_ref())
        } else {
            self.sans_face.as_ref()
        }
    }

    fn map_char(&self, ch: char, mono: bool) -> (u16, char, f32) {
        let Some(face) = self.face(mono) else {
            return (0, ch, 500.0);
        };
        let units = f32::from(face.units_per_em().max(1));
        if let Some(GlyphId(gid)) = face.glyph_index(ch) {
            let adv = f32::from(face.glyph_hor_advance(GlyphId(gid)).unwrap_or(0));
            return (gid, ch, adv * 1000.0 / units);
        }
        // Clean fallbacks for special symbols if absent from font.
        let fallback_ch = match ch {
            '☐' => Some('['),
            '☑' => Some('x'),
            '•' | '◦' | '▪' => Some('-'),
            _ => deunicode::deunicode_char(ch).and_then(|s| s.chars().next()),
        };
        if let Some(fc) = fallback_ch {
            if let Some(GlyphId(gid)) = face.glyph_index(fc) {
                let adv = f32::from(face.glyph_hor_advance(GlyphId(gid)).unwrap_or(0));
                return (gid, ch, adv * 1000.0 / units);
            }
        }
        if let Some(GlyphId(gid)) = face.glyph_index(' ') {
            let adv = f32::from(face.glyph_hor_advance(GlyphId(gid)).unwrap_or(0));
            return (gid, ch, adv * 1000.0 / units);
        }
        (0, ch, 500.0)
    }

    pub fn measure_pt(&self, text: &str, size: f32, mono: bool) -> f32 {
        let mut total_em = 0.0f32;
        for ch in text.nfc() {
            let (_, _, w_em) = self.map_char(ch, mono);
            total_em += w_em;
        }
        total_em * size / 1000.0
    }

    pub fn wrap_text(
        &self,
        text: &str,
        max_width_pt: f32,
        size: f32,
        mono: bool,
        preserve_whitespace: bool,
    ) -> Vec<String> {
        let max_w = max_width_pt.max(size.max(12.0));
        let mut lines = Vec::new();
        for raw_line in text.split('\n') {
            let line = raw_line.trim_end_matches('\r');
            if line.is_empty() {
                lines.push(String::new());
                continue;
            }
            if preserve_whitespace {
                let mut cur = String::new();
                let mut cur_w = 0.0f32;
                let mut idx = 0usize;
                let bytes = line.as_bytes();
                // Preserve leading whitespace block intact if it fits.
                while idx < bytes.len() && (bytes[idx] == b' ' || bytes[idx] == b'\t') {
                    let add = if bytes[idx] == b'\t' { "    " } else { " " };
                    let w = self.measure_pt(add, size, mono);
                    if cur_w + w <= max_w {
                        cur.push_str(add);
                        cur_w += w;
                    }
                    idx += 1;
                }
                let rest = &line[idx..];
                for token in split_keep_delims(rest) {
                    let tw = self.measure_pt(token, size, mono);
                    if cur_w + tw <= max_w || cur.trim().is_empty() && cur.is_empty() {
                        if cur_w + tw > max_w {
                            self.push_split_chars(
                                token, max_w, size, mono, &mut cur, &mut cur_w, &mut lines,
                            );
                        } else {
                            cur.push_str(token);
                            cur_w += tw;
                        }
                    } else {
                        lines.push(cur);
                        cur = String::new();
                        cur_w = 0.0;
                        let trimmed = token.trim_start();
                        let trim_w = self.measure_pt(trimmed, size, mono);
                        if trim_w > max_w {
                            self.push_split_chars(
                                trimmed, max_w, size, mono, &mut cur, &mut cur_w, &mut lines,
                            );
                        } else {
                            cur.push_str(trimmed);
                            cur_w = trim_w;
                        }
                    }
                }
                lines.push(cur);
            } else {
                let mut cur = String::new();
                let mut cur_w = 0.0f32;
                let space_w = self.measure_pt(" ", size, mono);
                for word in line.split_whitespace() {
                    let ww = self.measure_pt(word, size, mono);
                    if cur.is_empty() {
                        if ww <= max_w {
                            cur.push_str(word);
                            cur_w = ww;
                        } else {
                            self.push_split_chars(
                                word, max_w, size, mono, &mut cur, &mut cur_w, &mut lines,
                            );
                        }
                    } else if cur_w + space_w + ww <= max_w {
                        cur.push(' ');
                        cur.push_str(word);
                        cur_w += space_w + ww;
                    } else {
                        lines.push(cur);
                        cur = String::new();
                        cur_w = 0.0;
                        if ww <= max_w {
                            cur.push_str(word);
                            cur_w = ww;
                        } else {
                            self.push_split_chars(
                                word, max_w, size, mono, &mut cur, &mut cur_w, &mut lines,
                            );
                        }
                    }
                }
                if !cur.is_empty() {
                    lines.push(cur);
                }
            }
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines
    }

    #[allow(clippy::too_many_arguments)]
    fn push_split_chars(
        &self,
        word: &str,
        max_w: f32,
        size: f32,
        mono: bool,
        cur: &mut String,
        cur_w: &mut f32,
        lines: &mut Vec<String>,
    ) {
        for ch in word.chars() {
            let cw = self.measure_pt(&ch.to_string(), size, mono);
            if !cur.is_empty() && *cur_w + cw > max_w {
                lines.push(std::mem::take(cur));
                *cur_w = 0.0;
            }
            cur.push(ch);
            *cur_w += cw;
        }
    }

    pub fn encode_text_hex(&mut self, text: &str, mono: bool) -> String {
        let mut hex = String::with_capacity(text.len() * 4 + 2);
        hex.push('<');
        for ch in text.nfc() {
            let (gid, orig_ch, _) = self.map_char(ch, mono);
            let map = if mono {
                &mut self.used_mono
            } else {
                &mut self.used_sans
            };
            map.entry(gid).or_insert(orig_ch);
            hex.push_str(&format!("{gid:04X}"));
        }
        hex.push('>');
        hex
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_ops(
        &mut self,
        font_res: &str,
        text: &str,
        x: f32,
        y: f32,
        style: &TextStyle,
        align: TextAlign,
        angle_deg: f32,
    ) -> String {
        self.draw_text_ops_with_gs(font_res, None, text, x, y, style, align, angle_deg)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_ops_with_gs(
        &mut self,
        font_res: &str,
        gs_name: Option<&str>,
        text: &str,
        x: f32,
        y: f32,
        style: &TextStyle,
        align: TextAlign,
        angle_deg: f32,
    ) -> String {
        if text.is_empty() {
            return String::new();
        }
        let width_pt = self.measure_pt(text, style.size, style.mono);
        let hex_str = self.encode_text_hex(text, style.mono);
        let [r, g, b] = style.color;
        let dx = match align {
            TextAlign::Left => 0.0,
            TextAlign::Center => -width_pt * 0.5,
            TextAlign::Right => -width_pt,
        };
        let dy = if angle_deg.abs() > 0.01 && align == TextAlign::Center {
            -style.size * 0.35
        } else {
            0.0
        };

        let rad = angle_deg.to_radians();
        let cos = rad.cos();
        let sin = rad.sin();
        let tx = x + dx * cos - dy * sin;
        let ty = y + dx * sin + dy * cos;

        // Combine rotation with optional italic slant (12 deg -> tan = 0.2125).
        let skew = if style.italic { 0.2125 } else { 0.0 };
        let a = cos;
        let b_m = sin;
        let c = -sin + cos * skew;
        let d = cos + sin * skew;

        let mut out = String::from("q ");
        if let Some(gs) = gs_name {
            out.push_str(&format!("/{gs} gs "));
        }
        out.push_str(&format!("{r:.4} {g:.4} {b:.4} rg "));
        if style.bold {
            let sw = (style.size * 0.032).max(0.25);
            out.push_str(&format!("{r:.4} {g:.4} {b:.4} RG {sw:.3} w 2 Tr "));
        }
        out.push_str(&format!(
            "BT /{font_res} {:.2} Tf {a:.5} {b_m:.5} {c:.5} {d:.5} {tx:.3} {ty:.3} Tm {hex_str} Tj ET ",
            style.size
        ));
        if style.bold {
            out.push_str("0 Tr ");
        }
        if style.underline && angle_deg.abs() < 0.01 {
            let uy = ty - style.size * 0.14;
            let lw = (style.size * 0.06).max(0.5);
            out.push_str(&format!(
                "{r:.4} {g:.4} {b:.4} RG {lw:.2} w {tx:.3} {uy:.3} m {:.3} {uy:.3} l S ",
                tx + width_pt
            ));
        }
        if style.strikeout && angle_deg.abs() < 0.01 {
            let sy = ty + style.size * 0.28;
            let lw = (style.size * 0.06).max(0.5);
            out.push_str(&format!(
                "{r:.4} {g:.4} {b:.4} RG {lw:.2} w {tx:.3} {sy:.3} m {:.3} {sy:.3} l S ",
                tx + width_pt
            ));
        }
        out.push_str("Q\n");
        out
    }

    pub fn embed_sans(&self, doc: &mut Document) -> Result<ObjectId> {
        embed_ttf_cidfont(doc, NOTO_SANS_TTF, "OmniUtilityNotoSans", &self.used_sans)
    }

    pub fn embed_mono(&self, doc: &mut Document) -> Result<ObjectId> {
        embed_ttf_cidfont(doc, MONO_TTF, "OmniUtilityNotoSansMono", &self.used_mono)
    }
}

fn split_keep_delims(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut prev_ws = false;
    for (i, ch) in s.char_indices() {
        let is_ws = ch == ' ' || ch == '\t';
        if i > start && is_ws != prev_ws {
            out.push(&s[start..i]);
            start = i;
        }
        prev_ws = is_ws;
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

fn embed_ttf_cidfont(
    doc: &mut Document,
    ttf_bytes: &[u8],
    base_name: &str,
    used: &BTreeMap<u16, char>,
) -> Result<ObjectId> {
    let face = Face::parse(ttf_bytes, 0)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("font parse: {e:?}")))?;
    let units = f32::from(face.units_per_em().max(1));
    let scale = 1000.0 / units;
    let ascent = (f32::from(face.ascender()) * scale).round() as i64;
    let descent = (f32::from(face.descender()) * scale).round() as i64;
    let cap_h = face
        .capital_height()
        .map(|v| (f32::from(v) * scale).round() as i64)
        .unwrap_or(ascent);
    let bbox = face.global_bounding_box();
    let font_bbox = vec![
        Object::Integer((f32::from(bbox.x_min) * scale).round() as i64),
        Object::Integer((f32::from(bbox.y_min) * scale).round() as i64),
        Object::Integer((f32::from(bbox.x_max) * scale).round() as i64),
        Object::Integer((f32::from(bbox.y_max) * scale).round() as i64),
    ];

    // Compress TrueType font stream while keeping /Length1 = uncompressed byte len.
    let mut font_stream = Stream::new(
        dictionary! { "Length1" => ttf_bytes.len() as i64 },
        ttf_bytes.to_vec(),
    );
    let _ = font_stream.compress();
    let font_file_id = doc.add_object(font_stream);

    let descriptor_id = doc.add_object(dictionary! {
        "Type" => "FontDescriptor",
        "FontName" => base_name,
        "Flags" => 32,
        "FontBBox" => font_bbox,
        "ItalicAngle" => 0,
        "Ascent" => ascent,
        "Descent" => descent,
        "CapHeight" => cap_h,
        "StemV" => 80,
        "FontFile2" => font_file_id,
    });

    // Build /W array from used glyph IDs (always include gid 0).
    let mut gids: BTreeMap<u16, i64> = BTreeMap::new();
    gids.insert(
        0,
        (f32::from(face.glyph_hor_advance(GlyphId(0)).unwrap_or(500)) * scale).round() as i64,
    );
    for &gid in used.keys() {
        let w =
            (f32::from(face.glyph_hor_advance(GlyphId(gid)).unwrap_or(500)) * scale).round() as i64;
        gids.insert(gid, w);
    }

    let mut w_array: Vec<Object> = Vec::new();
    let mut run_start: Option<u16> = None;
    let mut run_prev: u16 = 0;
    let mut run_widths: Vec<Object> = Vec::new();
    for (&gid, &w) in &gids {
        match run_start {
            Some(_) if gid == run_prev + 1 => {
                run_widths.push(Object::Integer(w));
                run_prev = gid;
            }
            Some(start) => {
                w_array.push(Object::Integer(i64::from(start)));
                w_array.push(Object::Array(std::mem::take(&mut run_widths)));
                run_start = Some(gid);
                run_prev = gid;
                run_widths.push(Object::Integer(w));
            }
            None => {
                run_start = Some(gid);
                run_prev = gid;
                run_widths.push(Object::Integer(w));
            }
        }
    }
    if let Some(start) = run_start {
        w_array.push(Object::Integer(i64::from(start)));
        w_array.push(Object::Array(run_widths));
    }

    let cid_font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "CIDFontType2",
        "BaseFont" => base_name,
        "CIDSystemInfo" => dictionary! {
            "Registry" => Object::String(b"Adobe".to_vec(), StringFormat::Literal),
            "Ordering" => Object::String(b"Identity".to_vec(), StringFormat::Literal),
            "Supplement" => 0,
        },
        "FontDescriptor" => descriptor_id,
        "DW" => 500,
        "W" => w_array,
        "CIDToGIDMap" => "Identity",
    });

    // Build ToUnicode CMap in chunks of <= 100 bfchar entries.
    let mut cmap_text = String::from(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n\
         /CMapType 2 def\n\
         1 begincodespacerange\n\
         <0000> <FFFF>\n\
         endcodespacerange\n",
    );
    let entries: Vec<(u16, char)> = used.iter().map(|(&g, &c)| (g, c)).collect();
    if entries.is_empty() {
        cmap_text.push_str("1 beginbfchar\n<0000> <0020>\nendbfchar\n");
    } else {
        for chunk in entries.chunks(100) {
            cmap_text.push_str(&format!("{} beginbfchar\n", chunk.len()));
            for &(gid, ch) in chunk {
                let mut u16_buf = [0u16; 2];
                let units16 = ch.encode_utf16(&mut u16_buf);
                let mut dst = String::new();
                for u in units16 {
                    dst.push_str(&format!("{u:04X}"));
                }
                cmap_text.push_str(&format!("<{gid:04X}> <{dst}>\n"));
            }
            cmap_text.push_str("endbfchar\n");
        }
    }
    cmap_text.push_str(
        "endcmap\n\
         CMapName currentdict /CMap defineresource pop\n\
         end\n\
         end\n",
    );
    let mut cmap_stream = Stream::new(dictionary! {}, cmap_text.into_bytes());
    let _ = cmap_stream.compress();
    let cmap_id = doc.add_object(cmap_stream);

    let type0_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type0",
        "BaseFont" => base_name,
        "Encoding" => "Identity-H",
        "DescendantFonts" => vec![Object::Reference(cid_font_id)],
        "ToUnicode" => cmap_id,
    });
    Ok(type0_id)
}

pub(crate) fn pick_unused_font_name(doc: &Document, page_id: ObjectId, prefix: &str) -> String {
    let resources = merged_page_resources(doc, page_id);
    let fonts = resources.get(b"Font").ok().and_then(|o| deref_dict(doc, o));
    let mut idx = 0usize;
    loop {
        let candidate = format!("{prefix}{idx}");
        let taken = fonts.map(|f| f.has(candidate.as_bytes())).unwrap_or(false);
        if !taken {
            return candidate;
        }
        idx += 1;
    }
}

pub(crate) fn attach_font_to_page(
    doc: &mut Document,
    page_id: ObjectId,
    font_name: &str,
    font_id: ObjectId,
) {
    let mut resources = merged_page_resources(doc, page_id);
    let mut fonts = resources
        .get(b"Font")
        .ok()
        .and_then(|o| deref_dict(doc, o))
        .cloned()
        .unwrap_or_default();
    fonts.set(font_name.as_bytes(), Object::Reference(font_id));
    resources.set("Font", Object::Dictionary(fonts));
    if let Ok(pd) = doc.get_dictionary_mut(page_id) {
        pd.set("Resources", Object::Dictionary(resources));
    }
}

pub(crate) fn ensure_ext_gstate(doc: &mut Document, page_id: ObjectId, gs_name: &str, alpha: f32) {
    let a = alpha.clamp(0.01, 1.0);
    let gs_id = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => a,
        "CA" => a,
        "BM" => "Normal",
    });
    let mut resources = merged_page_resources(doc, page_id);
    let mut ext_gs = resources
        .get(b"ExtGState")
        .ok()
        .and_then(|o| deref_dict(doc, o))
        .cloned()
        .unwrap_or_default();
    ext_gs.set(gs_name.as_bytes(), Object::Reference(gs_id));
    resources.set("ExtGState", Object::Dictionary(ext_gs));
    if let Ok(pd) = doc.get_dictionary_mut(page_id) {
        pd.set("Resources", Object::Dictionary(resources));
    }
}

// =========================================================================
// ToUnicode CMap parsing & multi-encoding PDF text extraction
// =========================================================================

pub(crate) fn parse_hex_u16(token: &str) -> Option<u16> {
    let inner = token.trim().trim_start_matches('<').trim_end_matches('>');
    if inner.is_empty() || inner.len() > 4 {
        return None;
    }
    u16::from_str_radix(inner, 16).ok()
}

pub(crate) fn decode_utf16be_hex(token: &str) -> String {
    let inner = token.trim().trim_start_matches('<').trim_end_matches('>');
    let bytes: Vec<u8> = (0..inner.len() / 2)
        .filter_map(|i| u8::from_str_radix(&inner[i * 2..i * 2 + 2], 16).ok())
        .collect();
    if bytes.len() >= 2 && bytes.len().is_multiple_of(2) {
        let u16s: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

pub(crate) fn parse_tounicode_cmap(data: &[u8]) -> HashMap<u16, String> {
    let text = String::from_utf8_lossy(data);
    let mut toks: Vec<String> = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
        } else if b == b'<' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != b'>' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            toks.push(text[start..i].to_owned());
        } else if b == b'[' || b == b']' {
            toks.push((b as char).to_string());
            i += 1;
        } else if b == b'%' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else {
            let start = i;
            while i < bytes.len()
                && !bytes[i].is_ascii_whitespace()
                && !matches!(bytes[i], b'<' | b'[' | b']' | b'%')
            {
                i += 1;
            }
            toks.push(text[start..i].to_owned());
        }
    }
    let mut map = HashMap::new();
    let mut idx = 0;
    while idx < toks.len() {
        match toks[idx].as_str() {
            "beginbfchar" => {
                idx += 1;
                while idx + 1 < toks.len() && toks[idx] != "endbfchar" {
                    if toks[idx].starts_with('<') && toks[idx + 1].starts_with('<') {
                        if let Some(cid) = parse_hex_u16(&toks[idx]) {
                            map.insert(cid, decode_utf16be_hex(&toks[idx + 1]));
                        }
                        idx += 2;
                    } else {
                        idx += 1;
                    }
                }
            }
            "beginbfrange" => {
                idx += 1;
                while idx + 2 < toks.len() && toks[idx] != "endbfrange" {
                    let (Some(start_cid), Some(end_cid)) =
                        (parse_hex_u16(&toks[idx]), parse_hex_u16(&toks[idx + 1]))
                    else {
                        idx += 1;
                        continue;
                    };
                    if toks[idx + 2] == "[" {
                        let mut k = idx + 3;
                        let mut offset = 0u16;
                        while k < toks.len() && toks[k] != "]" {
                            if toks[k].starts_with('<') {
                                let cid = start_cid.saturating_add(offset);
                                if cid <= end_cid {
                                    map.insert(cid, decode_utf16be_hex(&toks[k]));
                                }
                                offset = offset.saturating_add(1);
                            }
                            k += 1;
                        }
                        idx = k + 1;
                    } else if let Some(base_uni) = parse_hex_u16(&toks[idx + 2]) {
                        for offset in 0..=(end_cid.saturating_sub(start_cid)) {
                            if let Some(ch) =
                                char::from_u32(u32::from(base_uni) + u32::from(offset))
                            {
                                map.insert(start_cid + offset, ch.to_string());
                            }
                        }
                        idx += 3;
                    } else {
                        idx += 1;
                    }
                }
            }
            _ => idx += 1,
        }
    }
    map
}

pub(crate) fn page_font_cmaps(
    doc: &Document,
    page_id: ObjectId,
) -> HashMap<Vec<u8>, HashMap<u16, String>> {
    let mut out = HashMap::new();
    let res = merged_page_resources(doc, page_id);
    if let Some(fonts) = res.get(b"Font").ok().and_then(|o| deref_dict(doc, o)) {
        for (name, obj) in fonts.iter() {
            if let Some(fd) = deref_dict(doc, obj) {
                if let Ok(to_uni_id) = fd.get(b"ToUnicode").and_then(Object::as_reference) {
                    if let Ok(Object::Stream(s)) = doc.get_object(to_uni_id) {
                        let bytes = s
                            .decompressed_content()
                            .unwrap_or_else(|_| s.content.clone());
                        let cmap = parse_tounicode_cmap(&bytes);
                        if !cmap.is_empty() {
                            out.insert(name.clone(), cmap);
                        }
                    }
                }
            }
        }
    }
    out
}

pub(crate) type TextSpan = (usize, usize, usize, usize);

pub(crate) fn decode_pdf_bytes_with_spans(
    raw: &[u8],
    cmap: Option<&HashMap<u16, String>>,
) -> (String, Vec<TextSpan>) {
    let mut text = String::new();
    let mut spans = Vec::new();
    if let Some(cm) = cmap.filter(|m| !m.is_empty()) {
        if raw.len().is_multiple_of(2) {
            for (i, pair) in raw.as_chunks::<2>().0.iter().enumerate() {
                let cid = u16::from_be_bytes(*pair);
                if let Some(s) = cm.get(&cid) {
                    let cs = text.len();
                    text.push_str(s);
                    let ce = text.len();
                    spans.push((cs, ce, i * 2, i * 2 + 2));
                }
            }
            return (text, spans);
        }
        // Single-byte ToUnicode fallback (e.g. Type1/TrueType 1-byte CMap)
        for (i, &b) in raw.iter().enumerate() {
            let cid = u16::from(b);
            if let Some(s) = cm.get(&cid) {
                let cs = text.len();
                text.push_str(s);
                let ce = text.len();
                spans.push((cs, ce, i, i + 1));
            } else if b.is_ascii_graphic() || b == b' ' {
                let cs = text.len();
                text.push(char::from(b));
                let ce = text.len();
                spans.push((cs, ce, i, i + 1));
            }
        }
        if !text.is_empty() {
            return (text, spans);
        }
    }
    if raw.starts_with(b"\xFE\xFF") && raw.len().is_multiple_of(2) {
        let u16s: Vec<u16> = raw[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        for (i, res) in char::decode_utf16(u16s).enumerate() {
            let ch = res.unwrap_or('\u{FFFD}');
            let cs = text.len();
            text.push(ch);
            let ce = text.len();
            spans.push((cs, ce, 2 + i * 2, 2 + i * 2 + 2));
        }
        return (text, spans);
    }
    if let Ok(s) = std::str::from_utf8(raw) {
        for (idx, ch) in s.char_indices() {
            let cs = text.len();
            text.push(ch);
            let ce = text.len();
            spans.push((cs, ce, idx, idx + ch.len_utf8()));
        }
    } else {
        for (idx, &b) in raw.iter().enumerate() {
            let cs = text.len();
            text.push(char::from(b));
            let ce = text.len();
            spans.push((cs, ce, idx, idx + 1));
        }
    }
    (text, spans)
}

pub(crate) fn extract_text_per_page(data: &[u8]) -> Result<Vec<String>> {
    if let Ok(Ok(pages)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pdf_extract::extract_text_from_mem_by_pages(data)
    })) {
        if pages.iter().any(|p| !p.trim().is_empty()) {
            return Ok(pages);
        }
    }
    lopdf_extract_pages(data)
}

pub(crate) fn extract_text(data: &[u8]) -> Result<String> {
    if let Ok(Ok(t)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pdf_extract::extract_text_from_mem(data)
    })) {
        if !t.trim().is_empty() {
            return Ok(t);
        }
    }
    let pages = lopdf_extract_pages(data)?;
    let joined = pages.join("\n");
    if joined.trim().is_empty() {
        Err(ToolError::new(
            ErrorCode::DecodeError,
            "không tìm thấy text trong PDF",
        ))
    } else {
        Ok(joined)
    }
}

fn lopdf_extract_pages(data: &[u8]) -> Result<Vec<String>> {
    let doc = Document::load_mem(data)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
    let mut out_pages = Vec::new();
    for (_, pid) in doc.get_pages() {
        let cmaps = page_font_cmaps(&doc, pid);
        let mut page_text = String::new();
        let mut cur_font: Vec<u8> = Vec::new();
        if let Ok(content) = doc.get_and_decode_page_content(pid) {
            for op in &content.operations {
                match op.operator.as_str() {
                    "Tf" => {
                        if let Some(name) = op.operands.first().and_then(|o| o.as_name().ok()) {
                            cur_font = name.to_vec();
                        }
                    }
                    "Tj" | "'" => {
                        if let Some(Object::String(raw, _)) = op.operands.first() {
                            let (s, _) = decode_pdf_bytes_with_spans(raw, cmaps.get(&cur_font));
                            page_text.push_str(&s);
                        }
                        if op.operator == "'" {
                            page_text.push('\n');
                        }
                    }
                    "\"" => {
                        if let Some(Object::String(raw, _)) = op.operands.get(2) {
                            let (s, _) = decode_pdf_bytes_with_spans(raw, cmaps.get(&cur_font));
                            page_text.push_str(&s);
                            page_text.push('\n');
                        }
                    }
                    "TJ" => {
                        if let Some(Object::Array(items)) = op.operands.first() {
                            for item in items {
                                match item {
                                    Object::String(raw, _) => {
                                        let (s, _) =
                                            decode_pdf_bytes_with_spans(raw, cmaps.get(&cur_font));
                                        page_text.push_str(&s);
                                    }
                                    Object::Integer(kern) if *kern < -180 => {
                                        page_text.push(' ');
                                    }
                                    Object::Real(kern) if *kern < -180.0 => {
                                        page_text.push(' ');
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    "Td" | "TD" | "T*" | "ET"
                        if !page_text.ends_with('\n') && !page_text.is_empty() =>
                    {
                        page_text.push('\n');
                    }
                    _ => {}
                }
            }
        }
        out_pages.push(page_text);
    }
    if out_pages.iter().all(|p| p.trim().is_empty()) {
        Err(ToolError::new(
            ErrorCode::DecodeError,
            "không tìm thấy text trong PDF",
        ))
    } else {
        Ok(out_pages)
    }
}
