//! Code formatters, minifiers, and validators for CSS, HTML, XML, SQL, and YAML.

use omni_utility_core::{Result, ToolError};
use quick_xml::events::Event;
use quick_xml::Reader;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

static RE_SPACE_TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("regex"));

// ---------------------------------------------------------------------------
// CSS minifier & pretty-printer
// ---------------------------------------------------------------------------

fn is_selector_colon(chars: &[char], colon_idx: usize, paren_depth: usize) -> bool {
    if paren_depth > 0 {
        return false;
    }
    let mut i = colon_idx + 1;
    let mut in_str: Option<char> = None;
    let mut in_comment = false;
    while i < chars.len() {
        let c = chars[i];
        if in_comment {
            if c == '*' && chars.get(i + 1) == Some(&'/') {
                in_comment = false;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if let Some(q) = in_str {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            in_comment = true;
            i += 2;
            continue;
        }
        if c == '"' || c == '\'' {
            in_str = Some(c);
            i += 1;
            continue;
        }
        if c == '{' {
            return true;
        }
        if c == ';' || c == '}' {
            return false;
        }
        i += 1;
    }
    false
}

/// Minify CSS preserving strings, descendant `:hover` selectors, and optional `/*!` license comments.
pub(super) fn minify_css_opts(css: &str, keep_license: bool) -> String {
    let mut out = String::with_capacity(css.len());
    let mut in_comment = false;
    let mut keeping_comment = false;
    let mut in_string: Option<char> = None;
    let mut prev_space = false;
    let mut paren_depth = 0usize;
    let chars: Vec<char> = css.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if in_comment {
            if c == '*' && chars.get(i + 1) == Some(&'/') {
                if keeping_comment {
                    out.push_str("*/");
                }
                in_comment = false;
                keeping_comment = false;
                i += 2;
                continue;
            }
            if keeping_comment {
                out.push(c);
            }
            i += 1;
            continue;
        }
        if let Some(q) = in_string {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.get(i + 1) {
                    out.push(*n);
                    i += 2;
                    continue;
                }
            }
            if c == q {
                in_string = None;
            }
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            in_comment = true;
            keeping_comment = keep_license && chars.get(i + 2) == Some(&'!');
            if keeping_comment {
                out.push_str("/*");
            }
            i += 2;
            continue;
        }
        if c == '"' || c == '\'' {
            in_string = Some(c);
            out.push(c);
            prev_space = false;
            i += 1;
            continue;
        }
        if c == '(' {
            paren_depth += 1;
            if out.ends_with(' ') && out.trim_end_matches(' ').ends_with("url") {
                out.pop();
            }
            out.push(c);
            prev_space = false;
            i += 1;
            continue;
        }
        if c == ')' {
            paren_depth = paren_depth.saturating_sub(1);
            while out.ends_with(' ') {
                out.pop();
            }
            out.push(c);
            prev_space = false;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            if !prev_space && !out.is_empty() && !out.ends_with(['{', '}', ';', ':', ',', '(']) {
                out.push(' ');
            }
            prev_space = true;
            i += 1;
            continue;
        }
        if matches!(c, '{' | '}' | ';' | ',') {
            while out.ends_with(' ') {
                out.pop();
            }
            if c == '}' && out.ends_with(';') {
                out.pop();
            }
            out.push(c);
            prev_space = false;
            i += 1;
            continue;
        }
        if c == ':' {
            let selector_colon = is_selector_colon(&chars, i, paren_depth);
            if !selector_colon {
                while out.ends_with(' ') {
                    out.pop();
                }
            } else {
                // Keep a single space before `:` only when preceded by a selector token (descendant `:hover`).
                let keep_descendant_space = out.ends_with(' ') && {
                    let before = out.trim_end_matches(' ');
                    before.chars().last().is_some_and(|ch| {
                        ch.is_alphanumeric() || matches!(ch, '*' | ']' | ')' | '-' | '_')
                    })
                };
                if !keep_descendant_space {
                    while out.ends_with(' ') {
                        out.pop();
                    }
                }
            }
            out.push(':');
            prev_space = false;
            i += 1;
            continue;
        }
        out.push(c);
        prev_space = false;
        i += 1;
    }
    out.trim().to_owned()
}

pub(super) fn pretty_css(css: &str) -> String {
    let mini = minify_css_opts(css, true);
    let mut out = String::new();
    let mut indent = 0usize;
    let mut in_string: Option<char> = None;
    let mut in_comment = false;
    let chars: Vec<char> = mini.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_comment {
            out.push(c);
            if c == '*' && chars.get(i + 1) == Some(&'/') {
                out.push('/');
                out.push('\n');
                out.push_str(&"  ".repeat(indent));
                in_comment = false;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if let Some(q) = in_string {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.get(i + 1) {
                    out.push(*n);
                    i += 2;
                    continue;
                }
            }
            if c == q {
                in_string = None;
            }
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            in_comment = true;
            out.push_str("/*");
            i += 2;
            continue;
        }
        if c == '"' || c == '\'' {
            in_string = Some(c);
            out.push(c);
            i += 1;
            continue;
        }
        match c {
            '{' => {
                out.push_str(" {\n");
                indent += 1;
                out.push_str(&"  ".repeat(indent));
            }
            '}' => {
                indent = indent.saturating_sub(1);
                if !out.ends_with('\n') {
                    out.push('\n');
                } else {
                    while out.ends_with(' ') {
                        out.pop();
                    }
                }
                out.push_str(&"  ".repeat(indent));
                out.push_str("}\n");
                if indent > 0 {
                    out.push_str(&"  ".repeat(indent));
                }
            }
            ';' => {
                out.push_str(";\n");
                out.push_str(&"  ".repeat(indent));
            }
            _ => out.push(c),
        }
        i += 1;
    }
    out.trim_end().to_owned()
}

// ---------------------------------------------------------------------------
// HTML formatter & minifier (preserving <pre>, <textarea>, <script>, <style>)
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum HtmlTok {
    Tag(String),
    Comment(String),
    Text(String),
    RawBlock(String),
}

fn tag_name_lower(tag: &str) -> String {
    let trimmed = tag.trim().trim_start_matches('<').trim_start_matches('/');
    trimmed
        .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn is_html_void_tag(tag: &str) -> bool {
    matches!(
        tag_name_lower(tag).as_str(),
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn html_tokens(input: &str, keep_comments: bool) -> Vec<HtmlTok> {
    let mut out = Vec::new();
    let mut i = 0;
    let lower = input.to_ascii_lowercase();
    while i < input.len() {
        let rest = &input[i..];
        let Some(start) = rest.find('<') else {
            out.push(HtmlTok::Text(rest.to_owned()));
            break;
        };
        if start > 0 {
            out.push(HtmlTok::Text(rest[..start].to_owned()));
        }
        let abs_start = i + start;
        if input[abs_start..].starts_with("<!--") {
            if let Some(end) = input[abs_start + 4..].find("-->") {
                if keep_comments {
                    out.push(HtmlTok::Comment(
                        input[abs_start..abs_start + 4 + end + 3].to_owned(),
                    ));
                }
                i = abs_start + 4 + end + 3;
            } else {
                break;
            }
            continue;
        }
        // Find closing `>` respecting quotes inside attributes.
        let mut end = input.len();
        let mut q: Option<char> = None;
        for (off, ch) in input[abs_start..].char_indices().skip(1) {
            if let Some(quote) = q {
                if ch == quote {
                    q = None;
                }
            } else if ch == '"' || ch == '\'' {
                q = Some(ch);
            } else if ch == '>' {
                end = abs_start + off + 1;
                break;
            }
        }
        let tag_str = input[abs_start..end].to_owned();
        let tname = tag_name_lower(&tag_str);
        if !tag_str.starts_with("</")
            && !tag_str.ends_with("/>")
            && matches!(
                tname.as_str(),
                "pre" | "textarea" | "script" | "style" | "code"
            )
        {
            let close_pat = format!("</{tname}>");
            if let Some(rel_close) = lower[end..].find(&close_pat) {
                let raw_end = end + rel_close + close_pat.len();
                out.push(HtmlTok::RawBlock(input[abs_start..raw_end].to_owned()));
                i = raw_end;
                continue;
            }
        }
        out.push(HtmlTok::Tag(tag_str));
        i = end;
    }
    out
}

pub(super) fn pretty_html_opts(html: &str, indent_width: usize, keep_comments: bool) -> String {
    let toks = html_tokens(html, keep_comments);
    if toks.is_empty() {
        return String::new();
    }
    let pad = " ".repeat(indent_width);
    let mut out = String::new();
    let mut indent = 0usize;
    let mut i = 0;
    while i < toks.len() {
        match &toks[i] {
            HtmlTok::Text(t) => {
                let trimmed = t.trim();
                if !trimmed.is_empty() {
                    out.push_str(&pad.repeat(indent));
                    out.push_str(trimmed);
                    out.push('\n');
                }
                i += 1;
            }
            HtmlTok::Comment(c) => {
                out.push_str(&pad.repeat(indent));
                out.push_str(c.trim());
                out.push('\n');
                i += 1;
            }
            HtmlTok::RawBlock(raw) => {
                out.push_str(&pad.repeat(indent));
                out.push_str(raw);
                out.push('\n');
                i += 1;
            }
            HtmlTok::Tag(tag) => {
                let t = tag.trim();
                if t.starts_with("</") {
                    indent = indent.saturating_sub(1);
                    out.push_str(&pad.repeat(indent));
                    out.push_str(t);
                    out.push('\n');
                    i += 1;
                    continue;
                }
                if t.starts_with("<!") || t.starts_with("<?") {
                    out.push_str(&pad.repeat(indent));
                    out.push_str(t);
                    out.push('\n');
                    i += 1;
                    continue;
                }
                let norm = if t.ends_with("/>") && !t.ends_with(" />") {
                    format!("{} />", t.trim_end_matches("/>"))
                } else if is_html_void_tag(t) && !t.ends_with("/>") {
                    format!("{} />", t.trim_end_matches('>'))
                } else {
                    t.to_owned()
                };
                if norm.ends_with("/>") || is_html_void_tag(&norm) {
                    out.push_str(&pad.repeat(indent));
                    out.push_str(&norm);
                    out.push('\n');
                    i += 1;
                    continue;
                }
                if i + 2 < toks.len() {
                    if let (HtmlTok::Text(text), HtmlTok::Tag(close)) = (&toks[i + 1], &toks[i + 2])
                    {
                        let c = close.trim();
                        if c.starts_with("</") && tag_name_lower(c) == tag_name_lower(&norm) {
                            out.push_str(&pad.repeat(indent));
                            out.push_str(&norm);
                            out.push_str(text.trim());
                            out.push_str(c);
                            out.push('\n');
                            i += 3;
                            continue;
                        }
                    }
                }
                out.push_str(&pad.repeat(indent));
                out.push_str(&norm);
                out.push('\n');
                indent += 1;
                i += 1;
            }
        }
    }
    if out.trim().is_empty() {
        String::new()
    } else {
        format!("{}\n", out.trim_end())
    }
}

pub(super) fn minify_html_opts(html: &str, keep_comments: bool) -> String {
    let toks = html_tokens(html, keep_comments);
    let mut out = String::new();
    for tok in toks {
        match tok {
            HtmlTok::Comment(c) => out.push_str(&c),
            HtmlTok::RawBlock(raw) => out.push_str(&raw),
            HtmlTok::Text(t) => {
                if !t.trim().is_empty() {
                    let collapsed = RE_SPACE_TOKEN.replace_all(t.trim(), " ");
                    out.push_str(&collapsed);
                }
            }
            HtmlTok::Tag(tag) => {
                let compact = RE_SPACE_TOKEN.replace_all(tag.trim(), " ");
                let compact = compact.replace(" >", ">");
                out.push_str(&compact);
                if compact.to_ascii_lowercase().starts_with("<!doctype") {
                    out.push(' ');
                }
            }
        }
    }
    let out = out.trim().to_owned();
    if out.to_ascii_lowercase().starts_with("<!doctype html>")
        && !out.starts_with("<!doctype html> ")
    {
        if let Some(rest) = out.get("<!doctype html>".len()..) {
            if !rest.starts_with(' ') {
                return format!("{} {rest}", &out[.."<!doctype html>".len()]);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Real XML formatter & validator via `quick_xml`
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum XmlNode {
    Decl(String),
    Pi(String),
    DocType(String),
    Comment(String),
    CData(String),
    Text(String),
    Empty {
        open: String,
    },
    Element {
        name: String,
        open: String,
        children: Vec<XmlNode>,
    },
}

fn byte_offset_to_line_col(s: &str, offset: u64) -> (usize, usize) {
    let target = (offset as usize).min(s.len());
    let mut line = 1usize;
    let mut col = 1usize;
    for (idx, ch) in s.char_indices() {
        if idx >= target {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

struct ParsedXml {
    nodes: Vec<XmlNode>,
    element_count: usize,
    root_name: Option<String>,
}

struct XmlParseErr {
    message: String,
    line: usize,
    column: usize,
    offset: u64,
}

type XmlStack = Vec<(String, String, Vec<XmlNode>)>;

fn parse_xml_nodes(raw: &str) -> std::result::Result<ParsedXml, XmlParseErr> {
    let mut reader = Reader::from_str(raw);
    reader.config_mut().trim_text(false);
    let mut stack: XmlStack = Vec::new();
    let mut roots: Vec<XmlNode> = Vec::new();
    let mut element_count = 0usize;
    let mut root_name: Option<String> = None;

    let push_node = |stack: &mut XmlStack, roots: &mut Vec<XmlNode>, node: XmlNode| {
        if let Some((_, _, children)) = stack.last_mut() {
            children.push(node);
        } else {
            roots.push(node);
        }
    };

    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(Event::Decl(e)) => {
                let inner = String::from_utf8_lossy(e.as_ref()).into_owned();
                push_node(
                    &mut stack,
                    &mut roots,
                    XmlNode::Decl(format!("<?{inner}?>")),
                );
            }
            Ok(Event::PI(e)) => {
                let inner = String::from_utf8_lossy(e.as_ref()).into_owned();
                push_node(&mut stack, &mut roots, XmlNode::Pi(format!("<?{inner}?>")));
            }
            Ok(Event::DocType(e)) => {
                let inner = String::from_utf8_lossy(e.as_ref()).into_owned();
                push_node(
                    &mut stack,
                    &mut roots,
                    XmlNode::DocType(format!("<!DOCTYPE {inner}>")),
                );
            }
            Ok(Event::Comment(e)) => {
                let inner = String::from_utf8_lossy(e.as_ref()).into_owned();
                push_node(
                    &mut stack,
                    &mut roots,
                    XmlNode::Comment(format!("<!--{inner}-->")),
                );
            }
            Ok(Event::CData(e)) => {
                let inner = String::from_utf8_lossy(e.as_ref()).into_owned();
                push_node(
                    &mut stack,
                    &mut roots,
                    XmlNode::CData(format!("<![CDATA[{inner}]]>")),
                );
            }
            Ok(Event::Text(e)) => {
                let inner = String::from_utf8_lossy(e.as_ref()).into_owned();
                if !inner.trim().is_empty() {
                    push_node(&mut stack, &mut roots, XmlNode::Text(inner));
                }
            }
            Ok(Event::Empty(e)) => {
                element_count += 1;
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if root_name.is_none() && stack.is_empty() {
                    root_name = Some(name);
                }
                let inner = String::from_utf8_lossy(e.as_ref()).into_owned();
                push_node(
                    &mut stack,
                    &mut roots,
                    XmlNode::Empty {
                        open: inner.trim().to_owned(),
                    },
                );
            }
            Ok(Event::Start(e)) => {
                element_count += 1;
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if root_name.is_none() && stack.is_empty() {
                    root_name = Some(name.clone());
                }
                let inner = String::from_utf8_lossy(e.as_ref()).into_owned();
                stack.push((name, inner.trim().to_owned(), Vec::new()));
            }
            Ok(Event::End(e)) => {
                let end_name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let Some((open_name, open, children)) = stack.pop() else {
                    let pos = reader.error_position();
                    let (line, column) = byte_offset_to_line_col(raw, pos);
                    return Err(XmlParseErr {
                        message: format!("Extra closing tag </{end_name}>"),
                        line,
                        column,
                        offset: pos,
                    });
                };
                if open_name != end_name {
                    let pos = reader.error_position();
                    let (line, column) = byte_offset_to_line_col(raw, pos);
                    return Err(XmlParseErr {
                        message: format!("Closing tag </{end_name}> does not match <{open_name}>"),
                        line,
                        column,
                        offset: pos,
                    });
                }
                push_node(
                    &mut stack,
                    &mut roots,
                    XmlNode::Element {
                        name: open_name,
                        open,
                        children,
                    },
                );
            }
            Err(e) => {
                let pos = reader.error_position();
                let (line, column) = byte_offset_to_line_col(raw, pos);
                return Err(XmlParseErr {
                    message: e.to_string(),
                    line,
                    column,
                    offset: pos,
                });
            }
        }
    }
    if let Some((unclosed, _, _)) = stack.pop() {
        let pos = raw.len() as u64;
        let (line, column) = byte_offset_to_line_col(raw, pos);
        return Err(XmlParseErr {
            message: format!("Tag <{unclosed}> is not closed"),
            line,
            column,
            offset: pos,
        });
    }
    Ok(ParsedXml {
        nodes: roots,
        element_count,
        root_name,
    })
}

fn render_xml_nodes(
    nodes: &[XmlNode],
    indent: usize,
    pad: &str,
    minify: bool,
    keep_comments: bool,
    out: &mut String,
) {
    for node in nodes {
        match node {
            XmlNode::Decl(s) | XmlNode::Pi(s) | XmlNode::DocType(s) => {
                if !minify {
                    out.push_str(&pad.repeat(indent));
                }
                out.push_str(s);
                if !minify {
                    out.push('\n');
                }
            }
            XmlNode::Comment(s) => {
                if keep_comments {
                    if !minify {
                        out.push_str(&pad.repeat(indent));
                    }
                    out.push_str(s);
                    if !minify {
                        out.push('\n');
                    }
                }
            }
            XmlNode::CData(s) => {
                if !minify {
                    out.push_str(&pad.repeat(indent));
                }
                out.push_str(s);
                if !minify {
                    out.push('\n');
                }
            }
            XmlNode::Text(t) => {
                if minify {
                    out.push_str(t.trim());
                } else {
                    out.push_str(&pad.repeat(indent));
                    out.push_str(t.trim());
                    out.push('\n');
                }
            }
            XmlNode::Empty { open } => {
                if minify {
                    out.push('<');
                    out.push_str(open);
                    out.push_str("/>");
                } else {
                    out.push_str(&pad.repeat(indent));
                    out.push('<');
                    out.push_str(open);
                    out.push_str(" />\n");
                }
            }
            XmlNode::Element {
                name,
                open,
                children,
            } => {
                // Single inline text node (or CDATA inside single-child leaf stays inline when minify).
                if let [XmlNode::Text(t)] = children.as_slice() {
                    if !minify {
                        out.push_str(&pad.repeat(indent));
                    }
                    out.push('<');
                    out.push_str(open);
                    out.push('>');
                    out.push_str(t.trim());
                    out.push_str("</");
                    out.push_str(name);
                    out.push('>');
                    if !minify {
                        out.push('\n');
                    }
                } else if children.is_empty() {
                    if !minify {
                        out.push_str(&pad.repeat(indent));
                    }
                    out.push('<');
                    out.push_str(open);
                    out.push_str("></");
                    out.push_str(name);
                    out.push('>');
                    if !minify {
                        out.push('\n');
                    }
                } else {
                    if !minify {
                        out.push_str(&pad.repeat(indent));
                    }
                    out.push('<');
                    out.push_str(open);
                    out.push('>');
                    if !minify {
                        out.push('\n');
                    }
                    render_xml_nodes(children, indent + 1, pad, minify, keep_comments, out);
                    if !minify {
                        out.push_str(&pad.repeat(indent));
                    }
                    out.push_str("</");
                    out.push_str(name);
                    out.push('>');
                    if !minify {
                        out.push('\n');
                    }
                }
            }
        }
    }
}

pub(super) fn handle_xml(
    slug: &str,
    raw: &str,
    indent_n: usize,
    minify: bool,
    keep_comments: bool,
) -> Result<Value> {
    if raw.trim().is_empty() {
        return Ok(if slug == "validate-xml" {
            json!({"valid": true, "text": ""})
        } else {
            json!({"text": ""})
        });
    }
    match parse_xml_nodes(raw) {
        Ok(parsed) => {
            let pad = " ".repeat(indent_n);
            let mut rendered = String::new();
            render_xml_nodes(&parsed.nodes, 0, &pad, minify, keep_comments, &mut rendered);
            if slug == "validate-xml" {
                Ok(json!({
                    "valid": true,
                    "text": rendered,
                    "root": parsed.root_name,
                    "elements": parsed.element_count
                }))
            } else {
                Ok(json!({"text": rendered}))
            }
        }
        Err(XmlParseErr {
            message: err,
            line,
            column,
            offset,
        }) => {
            if slug == "validate-xml" {
                Ok(json!({
                    "valid": false,
                    "error": err,
                    "line": line,
                    "column": column,
                    "offset": offset
                }))
            } else {
                Err(ToolError::field(
                    "xml",
                    format!("XML error at line {line}, column {column}: {err}"),
                ))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// String/comment-aware SQL tokenizer, formatter & minifier
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum SqlTok {
    Word(String),
    Quoted(String),
    Number(String),
    Op(String),
    LParen,
    RParen,
    Comma,
    Semi,
    Dot,
    LineComment(String),
    BlockComment(String),
}

fn tokenize_sql(sql: &str) -> Vec<SqlTok> {
    let chars: Vec<char> = sql.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // Line comment --
        if c == '-' && chars.get(i + 1) == Some(&'-') {
            let start = i;
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            out.push(SqlTok::LineComment(chars[start..i].iter().collect()));
            continue;
        }
        // MySQL # line comment
        if c == '#' {
            let start = i;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            out.push(SqlTok::LineComment(chars[start..i].iter().collect()));
            continue;
        }
        // Block comment /* ... */
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            let start = i;
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            out.push(SqlTok::BlockComment(chars[start..i].iter().collect()));
            continue;
        }
        // Dollar-quoted PostgreSQL string $$...$$
        if c == '$' && chars.get(i + 1) == Some(&'$') {
            let start = i;
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '$' && chars[i + 1] == '$') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            out.push(SqlTok::Quoted(chars[start..i].iter().collect()));
            continue;
        }
        // Single-quoted string or double/backtick quoted identifier
        if matches!(c, '\'' | '"' | '`') {
            let quote = c;
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() && quote == '\'' {
                    i += 2;
                    continue;
                }
                if chars[i] == quote {
                    if chars.get(i + 1) == Some(&quote) {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push(SqlTok::Quoted(chars[start..i].iter().collect()));
            continue;
        }
        // T-SQL [identifier]
        if c == '[' {
            let start = i;
            i += 1;
            while i < chars.len() && chars[i] != ']' {
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            out.push(SqlTok::Quoted(chars[start..i].iter().collect()));
            continue;
        }
        // Punctuation
        match c {
            '(' => {
                out.push(SqlTok::LParen);
                i += 1;
                continue;
            }
            ')' => {
                out.push(SqlTok::RParen);
                i += 1;
                continue;
            }
            ',' => {
                out.push(SqlTok::Comma);
                i += 1;
                continue;
            }
            ';' => {
                out.push(SqlTok::Semi);
                i += 1;
                continue;
            }
            '.' if !chars.get(i + 1).is_some_and(|n| n.is_ascii_digit()) => {
                out.push(SqlTok::Dot);
                i += 1;
                continue;
            }
            _ => {}
        }
        // Multi-char operators
        if let Some(next) = chars.get(i + 1).copied() {
            let two: String = [c, next].iter().collect();
            if matches!(
                two.as_str(),
                "<=" | ">=" | "!=" | "<>" | "||" | "::" | "->" | ":=" | "->>" | "!~"
            ) {
                if two == "->" && chars.get(i + 2) == Some(&'>') {
                    out.push(SqlTok::Op("->>".to_owned()));
                    i += 3;
                } else {
                    out.push(SqlTok::Op(two));
                    i += 2;
                }
                continue;
            }
        }
        if matches!(
            c,
            '=' | '<' | '>' | '+' | '-' | '*' | '/' | '%' | '!' | '&' | '|' | '^' | '~'
        ) {
            out.push(SqlTok::Op(c.to_string()));
            i += 1;
            continue;
        }
        // Number
        if c.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_')
            {
                i += 1;
            }
            out.push(SqlTok::Number(chars[start..i].iter().collect()));
            continue;
        }
        // Word / identifier / keyword (or N'...' / E'...' prefixed string)
        if c.is_alphabetic() || c == '_' || c == '@' || c == '$' {
            if matches!(c, 'N' | 'n' | 'E' | 'e' | 'X' | 'x' | 'B' | 'b')
                && chars.get(i + 1) == Some(&'\'')
            {
                let start = i;
                i += 2;
                while i < chars.len() {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 2;
                        continue;
                    }
                    if chars[i] == '\'' {
                        if chars.get(i + 1) == Some(&'\'') {
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                out.push(SqlTok::Quoted(chars[start..i].iter().collect()));
                continue;
            }
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            out.push(SqlTok::Word(chars[start..i].iter().collect()));
            continue;
        }
        out.push(SqlTok::Op(c.to_string()));
        i += 1;
    }
    out
}

fn is_sql_keyword(w: &str, dialect: &str) -> bool {
    let u = w.to_ascii_uppercase();
    let common = matches!(
        u.as_str(),
        "SELECT"
            | "DISTINCT"
            | "ALL"
            | "FROM"
            | "WHERE"
            | "AND"
            | "OR"
            | "NOT"
            | "IN"
            | "IS"
            | "NULL"
            | "TRUE"
            | "FALSE"
            | "AS"
            | "ON"
            | "USING"
            | "JOIN"
            | "INNER"
            | "LEFT"
            | "RIGHT"
            | "FULL"
            | "OUTER"
            | "CROSS"
            | "NATURAL"
            | "GROUP"
            | "BY"
            | "HAVING"
            | "ORDER"
            | "ASC"
            | "DESC"
            | "LIMIT"
            | "OFFSET"
            | "FETCH"
            | "FIRST"
            | "NEXT"
            | "ROWS"
            | "ONLY"
            | "UNION"
            | "INTERSECT"
            | "EXCEPT"
            | "INSERT"
            | "INTO"
            | "VALUES"
            | "UPDATE"
            | "SET"
            | "DELETE"
            | "CREATE"
            | "ALTER"
            | "DROP"
            | "TABLE"
            | "VIEW"
            | "INDEX"
            | "UNIQUE"
            | "PRIMARY"
            | "KEY"
            | "FOREIGN"
            | "REFERENCES"
            | "DEFAULT"
            | "CONSTRAINT"
            | "CHECK"
            | "IF"
            | "EXISTS"
            | "CASCADE"
            | "WITH"
            | "RECURSIVE"
            | "CASE"
            | "WHEN"
            | "THEN"
            | "ELSE"
            | "END"
            | "BETWEEN"
            | "LIKE"
            | "ILIKE"
            | "OVER"
            | "PARTITION"
            | "WINDOW"
            | "RETURNING"
            | "CONFLICT"
            | "DO"
            | "NOTHING"
            | "BEGIN"
            | "COMMIT"
            | "ROLLBACK"
            | "INT"
            | "INTEGER"
            | "BIGINT"
            | "SMALLINT"
            | "VARCHAR"
            | "TEXT"
            | "BOOLEAN"
            | "BOOL"
            | "TIMESTAMP"
            | "DATE"
            | "NUMERIC"
            | "DECIMAL"
            | "FLOAT"
            | "DOUBLE"
            | "JSON"
            | "JSONB"
            | "SERIAL"
            | "BIGSERIAL"
            | "AUTO_INCREMENT"
            | "AUTOINCREMENT"
    );
    if common {
        return true;
    }
    match dialect {
        "mysql" => matches!(
            u.as_str(),
            "DUPLICATE" | "REPLACE" | "SHOW" | "ENGINE" | "CHARSET"
        ),
        "postgresql" | "postgres" => matches!(u.as_str(), "LATERAL" | "ANALYZE" | "DISTINCT"),
        "sqlserver" | "tsql" => matches!(
            u.as_str(),
            "TOP" | "NOLOCK" | "NVARCHAR" | "BIT" | "IDENTITY"
        ),
        "sqlite" => matches!(u.as_str(), "PRAGMA" | "VACUUM" | "WITHOUT" | "ROWID"),
        _ => false,
    }
}

fn is_sql_func_name(w: &str) -> bool {
    matches!(
        w.to_ascii_lowercase().as_str(),
        "count"
            | "sum"
            | "avg"
            | "min"
            | "max"
            | "coalesce"
            | "nullif"
            | "ifnull"
            | "nvl"
            | "concat"
            | "substr"
            | "substring"
            | "lower"
            | "upper"
            | "trim"
            | "ltrim"
            | "rtrim"
            | "length"
            | "len"
            | "char_length"
            | "replace"
            | "round"
            | "floor"
            | "ceil"
            | "abs"
            | "cast"
            | "convert"
            | "now"
            | "current_timestamp"
            | "date"
            | "year"
            | "month"
            | "day"
            | "date_trunc"
            | "extract"
            | "row_number"
            | "rank"
            | "dense_rank"
            | "lag"
            | "lead"
            | "json_extract"
            | "jsonb_build_object"
            | "string_agg"
            | "group_concat"
            | "array_agg"
            | "exists"
            | "any"
            | "all"
            | "varchar"
            | "nvarchar"
            | "char"
            | "decimal"
            | "numeric"
    )
}

fn join_sql_expr(tokens: &[SqlTok], uppercase: bool, dialect: &str) -> String {
    let mut out = String::new();
    let mut paren_depth = 0usize;
    let mut prev: Option<&SqlTok> = None;

    for (idx, tok) in tokens.iter().enumerate() {
        let next = tokens.get(idx + 1);
        match tok {
            SqlTok::LParen => {
                let no_space = matches!(prev, Some(SqlTok::LParen))
                    || matches!(prev, Some(SqlTok::Word(w)) if is_sql_func_name(w));
                if !out.is_empty() && !no_space && !out.ends_with(['(', ' ', '\n', '.']) {
                    out.push(' ');
                }
                out.push('(');
                paren_depth += 1;
            }
            SqlTok::RParen => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push(')');
                paren_depth = paren_depth.saturating_sub(1);
            }
            SqlTok::Comma => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push_str(", ");
            }
            SqlTok::Dot => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push('.');
            }
            SqlTok::Semi => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push(';');
            }
            SqlTok::Op(op) => {
                let inside_solo_star = op == "*"
                    && paren_depth > 0
                    && matches!(prev, Some(SqlTok::LParen))
                    && matches!(next, Some(SqlTok::RParen));
                let is_cast = op == "::";
                if is_cast {
                    while out.ends_with(' ') {
                        out.pop();
                    }
                    out.push_str("::");
                } else if inside_solo_star {
                    out.push('*');
                } else {
                    if !out.is_empty() && !out.ends_with([' ', '(', '\n']) {
                        out.push(' ');
                    }
                    out.push_str(op);
                    if !matches!(next, Some(SqlTok::RParen | SqlTok::Comma | SqlTok::Semi)) {
                        out.push(' ');
                    }
                }
            }
            SqlTok::Word(w) => {
                let text = if uppercase && is_sql_keyword(w, dialect) {
                    w.to_ascii_uppercase()
                } else {
                    w.clone()
                };
                if !out.is_empty() && !out.ends_with([' ', '(', '.', '\n']) && !out.ends_with("::")
                {
                    out.push(' ');
                }
                out.push_str(&text);
            }
            SqlTok::Quoted(s) | SqlTok::Number(s) => {
                if !out.is_empty() && !out.ends_with([' ', '(', '.', '\n']) && !out.ends_with("::")
                {
                    out.push(' ');
                }
                out.push_str(s);
            }
            SqlTok::LineComment(c) | SqlTok::BlockComment(c) => {
                if !out.is_empty() && !out.ends_with([' ', '\n']) {
                    out.push(' ');
                }
                out.push_str(c);
                if matches!(tok, SqlTok::LineComment(_)) {
                    out.push('\n');
                }
            }
        }
        prev = Some(tok);
    }
    out.trim().to_owned()
}

fn split_top_level_commas(tokens: &[SqlTok]) -> Vec<&[SqlTok]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, tok) in tokens.iter().enumerate() {
        match tok {
            SqlTok::LParen => depth += 1,
            SqlTok::RParen => depth = depth.saturating_sub(1),
            SqlTok::Comma if depth == 0 => {
                parts.push(&tokens[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < tokens.len() {
        parts.push(&tokens[start..]);
    }
    parts
}

fn word_upper(tok: Option<&SqlTok>) -> Option<String> {
    match tok {
        Some(SqlTok::Word(w)) => Some(w.to_ascii_uppercase()),
        _ => None,
    }
}

fn format_sql_statement(
    tokens: &[SqlTok],
    indent_w: usize,
    uppercase: bool,
    dialect: &str,
) -> String {
    if tokens.is_empty() {
        return String::new();
    }
    let pad = " ".repeat(indent_w);
    // Preserve leading comments cleanly
    let mut lead_comments = Vec::new();
    let mut idx = 0usize;
    while idx < tokens.len()
        && matches!(
            tokens[idx],
            SqlTok::LineComment(_) | SqlTok::BlockComment(_)
        )
    {
        match &tokens[idx] {
            SqlTok::LineComment(c) | SqlTok::BlockComment(c) => lead_comments.push(c.clone()),
            _ => {}
        }
        idx += 1;
    }
    let body_toks = &tokens[idx..];
    if body_toks.is_empty() {
        return lead_comments.join("\n");
    }

    // Check top-level major clauses (depth == 0)
    #[derive(Clone, Debug)]
    struct Clause {
        name: String,
        start: usize,
        end: usize,
    }
    let mut clauses: Vec<Clause> = Vec::new();
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < body_toks.len() {
        match &body_toks[i] {
            SqlTok::LParen => depth += 1,
            SqlTok::RParen => depth = depth.saturating_sub(1),
            SqlTok::Word(w) if depth == 0 => {
                let u = w.to_ascii_uppercase();
                let next_u = word_upper(body_toks.get(i + 1));
                let third_u = word_upper(body_toks.get(i + 2));
                let matched: Option<(&str, usize)> =
                    match (u.as_str(), next_u.as_deref(), third_u.as_deref()) {
                        ("SELECT", _, _) => Some(("SELECT", 1)),
                        ("WITH", _, _) => Some(("WITH", 1)),
                        ("FROM", _, _) => Some(("FROM", 1)),
                        ("WHERE", _, _) => Some(("WHERE", 1)),
                        ("GROUP", Some("BY"), _) => Some(("GROUP BY", 2)),
                        ("ORDER", Some("BY"), _) => Some(("ORDER BY", 2)),
                        ("HAVING", _, _) => Some(("HAVING", 1)),
                        ("LIMIT", _, _) => Some(("LIMIT", 1)),
                        ("OFFSET", _, _) => Some(("OFFSET", 1)),
                        ("INSERT", Some("INTO"), _) => Some(("INSERT INTO", 2)),
                        ("VALUES", _, _) => Some(("VALUES", 1)),
                        ("UPDATE", _, _) => Some(("UPDATE", 1)),
                        ("SET", _, _) => Some(("SET", 1)),
                        ("DELETE", Some("FROM"), _) => Some(("DELETE FROM", 2)),
                        ("CREATE", Some("TABLE"), _) => Some(("CREATE TABLE", 2)),
                        ("RETURNING", _, _) => Some(("RETURNING", 1)),
                        ("UNION", Some("ALL"), _) => Some(("UNION ALL", 2)),
                        ("UNION", _, _) => Some(("UNION", 1)),
                        ("INTERSECT", _, _) => Some(("INTERSECT", 1)),
                        ("EXCEPT", _, _) => Some(("EXCEPT", 1)),
                        ("LEFT", Some("OUTER"), Some("JOIN")) => Some(("LEFT OUTER JOIN", 3)),
                        ("RIGHT", Some("OUTER"), Some("JOIN")) => Some(("RIGHT OUTER JOIN", 3)),
                        ("FULL", Some("OUTER"), Some("JOIN")) => Some(("FULL OUTER JOIN", 3)),
                        ("LEFT", Some("JOIN"), _) => Some(("LEFT JOIN", 2)),
                        ("RIGHT", Some("JOIN"), _) => Some(("RIGHT JOIN", 2)),
                        ("INNER", Some("JOIN"), _) => Some(("INNER JOIN", 2)),
                        ("FULL", Some("JOIN"), _) => Some(("FULL JOIN", 2)),
                        ("CROSS", Some("JOIN"), _) => Some(("CROSS JOIN", 2)),
                        ("JOIN", _, _) => Some(("JOIN", 1)),
                        ("ON", _, _) => Some(("ON", 1)),
                        _ => None,
                    };
                if let Some((kw, tok_len)) = matched {
                    // Don't treat `DELETE FROM` sub-clause or `ORDER BY` inside OVER(...) since depth==0 handles OVER!
                    clauses.push(Clause {
                        name: kw.to_owned(),
                        start: i,
                        end: i + tok_len,
                    });
                    i += tok_len;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }

    let mut formatted = String::new();
    if !lead_comments.is_empty() {
        formatted.push_str(&lead_comments.join("\n"));
        formatted.push('\n');
    }

    if clauses.is_empty() {
        formatted.push_str(&join_sql_expr(body_toks, uppercase, dialect));
        return formatted;
    }

    // Handle `WITH` CTEs or `CREATE TABLE` cleanly
    if clauses[0].name == "CREATE TABLE" {
        let rest = &body_toks[clauses[0].end..];
        if let Some(lp) = rest.iter().position(|t| matches!(t, SqlTok::LParen)) {
            if let Some(rp) = rest.iter().rposition(|t| matches!(t, SqlTok::RParen)) {
                let table_name = join_sql_expr(&rest[..lp], uppercase, dialect);
                let inner = &rest[lp + 1..rp];
                let cols = split_top_level_commas(inner);
                let kw = if uppercase {
                    "CREATE TABLE"
                } else {
                    "create table"
                };
                formatted.push_str(&format!("{kw} {table_name} (\n"));
                for (ci, col) in cols.iter().enumerate() {
                    let line = join_sql_expr(col, uppercase, dialect);
                    formatted.push_str(&format!("{pad}{line}"));
                    if ci + 1 < cols.len() {
                        formatted.push(',');
                    }
                    formatted.push('\n');
                }
                let tail = join_sql_expr(&rest[rp + 1..], uppercase, dialect);
                formatted.push(')');
                if !tail.is_empty() {
                    formatted.push(' ');
                    formatted.push_str(&tail);
                }
                return formatted;
            }
        }
    }

    for (ci, cl) in clauses.iter().enumerate() {
        let slice_end = clauses.get(ci + 1).map_or(body_toks.len(), |n| n.start);
        let body = &body_toks[cl.end..slice_end];
        let kw = if uppercase {
            cl.name.clone()
        } else {
            cl.name.to_ascii_lowercase()
        };

        match cl.name.as_str() {
            "SELECT" => {
                // Handle DISTINCT / TOP
                let (prefix_kw, items_slice) = match word_upper(body.first()).as_deref() {
                    Some("DISTINCT") => (
                        if uppercase {
                            "SELECT DISTINCT"
                        } else {
                            "select distinct"
                        },
                        &body[1..],
                    ),
                    _ => (kw.as_str(), body),
                };
                formatted.push_str(prefix_kw);
                formatted.push('\n');
                let items = split_top_level_commas(items_slice);
                for (ii, item) in items.iter().enumerate() {
                    let s = join_sql_expr(item, uppercase, dialect);
                    formatted.push_str(&format!("{pad}{s}"));
                    if ii + 1 < items.len() {
                        formatted.push(',');
                    }
                    formatted.push('\n');
                }
            }
            "WITH" => {
                formatted.push_str(&kw);
                formatted.push('\n');
                let ctes = split_top_level_commas(body);
                for (ii, cte) in ctes.iter().enumerate() {
                    let s = join_sql_expr(cte, uppercase, dialect);
                    formatted.push_str(&format!("{pad}{s}"));
                    if ii + 1 < ctes.len() {
                        formatted.push(',');
                    }
                    formatted.push('\n');
                }
            }
            "UPDATE" => {
                let target = join_sql_expr(body, uppercase, dialect);
                formatted.push_str(&format!("{kw} {target}\n"));
            }
            "SET" | "GROUP BY" | "ORDER BY" | "RETURNING" => {
                formatted.push_str(&kw);
                formatted.push('\n');
                let items = split_top_level_commas(body);
                for (ii, item) in items.iter().enumerate() {
                    let s = join_sql_expr(item, uppercase, dialect);
                    formatted.push_str(&format!("{pad}{s}"));
                    if ii + 1 < items.len() {
                        formatted.push(',');
                    }
                    formatted.push('\n');
                }
            }
            "WHERE" => {
                formatted.push_str(&kw);
                formatted.push('\n');
                // Split top-level AND / OR cleanly
                let mut cur_start = 0usize;
                let mut d = 0usize;
                let mut j = 0usize;
                while j < body.len() {
                    match &body[j] {
                        SqlTok::LParen => d += 1,
                        SqlTok::RParen => d = d.saturating_sub(1),
                        SqlTok::Word(w)
                            if d == 0
                                && (w.eq_ignore_ascii_case("AND")
                                    || w.eq_ignore_ascii_case("OR")) =>
                        {
                            let seg = join_sql_expr(&body[cur_start..j], uppercase, dialect);
                            if !seg.is_empty() {
                                formatted.push_str(&format!("{pad}{seg}\n"));
                            }
                            let conj = if uppercase {
                                w.to_ascii_uppercase()
                            } else {
                                w.to_ascii_lowercase()
                            };
                            // Attach conjunction to next segment
                            cur_start = j + 1;
                            // Find end of next segment to print `{pad}{conj} ...`
                            let mut k = cur_start;
                            let mut kd = 0usize;
                            while k < body.len() {
                                match &body[k] {
                                    SqlTok::LParen => kd += 1,
                                    SqlTok::RParen => kd = kd.saturating_sub(1),
                                    SqlTok::Word(nw)
                                        if kd == 0
                                            && (nw.eq_ignore_ascii_case("AND")
                                                || nw.eq_ignore_ascii_case("OR")) =>
                                    {
                                        break;
                                    }
                                    _ => {}
                                }
                                k += 1;
                            }
                            let next_seg = join_sql_expr(&body[cur_start..k], uppercase, dialect);
                            formatted.push_str(&format!("{pad}{conj} {next_seg}\n"));
                            j = k;
                            cur_start = k;
                            continue;
                        }
                        _ => {}
                    }
                    j += 1;
                }
                if cur_start < body.len() {
                    let seg = join_sql_expr(&body[cur_start..], uppercase, dialect);
                    if !seg.is_empty() {
                        formatted.push_str(&format!("{pad}{seg}\n"));
                    }
                }
            }
            "INSERT INTO" => {
                // `t(a, b)` -> `t (a, b)` (matching dev-format.web.jsonl!)
                let mut s = String::new();
                if let Some(lp) = body.iter().position(|t| matches!(t, SqlTok::LParen)) {
                    let tbl = join_sql_expr(&body[..lp], uppercase, dialect);
                    let cols_part = join_sql_expr(&body[lp..], uppercase, dialect);
                    s.push_str(&format!("{tbl} {cols_part}"));
                } else {
                    s.push_str(&join_sql_expr(body, uppercase, dialect));
                }
                formatted.push_str(&format!("{kw}\n{pad}{s}\n"));
            }
            "VALUES" => {
                formatted.push_str(&kw);
                formatted.push('\n');
                let tuples = split_top_level_commas(body);
                for (ti, tup) in tuples.iter().enumerate() {
                    let s = join_sql_expr(tup, uppercase, dialect);
                    formatted.push_str(&format!("{pad}{s}"));
                    if ti + 1 < tuples.len() {
                        formatted.push(',');
                    }
                    formatted.push('\n');
                }
            }
            "ON" => {
                let s = join_sql_expr(body, uppercase, dialect);
                formatted.push_str(&format!("{pad}{kw} {s}\n"));
            }
            _ => {
                let s = join_sql_expr(body, uppercase, dialect);
                if s.is_empty() {
                    formatted.push_str(&format!("{kw}\n"));
                } else {
                    formatted.push_str(&format!("{kw}\n{pad}{s}\n"));
                }
            }
        }
    }
    formatted.trim_end().to_owned()
}

pub(super) fn format_sql_opts(
    sql: &str,
    indent_w: usize,
    uppercase: bool,
    dialect: &str,
) -> String {
    if sql.trim().is_empty() {
        return String::new();
    }
    let had_trailing_semi = sql.trim_end().ends_with(';');
    let toks = tokenize_sql(sql);
    let mut stmts: Vec<Vec<SqlTok>> = Vec::new();
    let mut cur = Vec::new();
    for tok in toks {
        if matches!(tok, SqlTok::Semi) {
            if !cur.is_empty() {
                stmts.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(tok);
        }
    }
    if !cur.is_empty() {
        stmts.push(cur);
    }
    let multi = stmts.len() > 1;
    let formatted: Vec<String> = stmts
        .into_iter()
        .map(|s| {
            let body = format_sql_statement(&s, indent_w, uppercase, dialect);
            if had_trailing_semi || multi {
                format!("{body};")
            } else {
                body
            }
        })
        .collect();
    formatted.join("\n\n")
}

pub(super) fn minify_sql_opts(sql: &str, keep_comments: bool) -> String {
    if sql.trim().is_empty() {
        return String::new();
    }
    let toks = tokenize_sql(sql);
    let mut out = String::with_capacity(sql.len());
    let mut prev: Option<SqlTok> = None;

    for tok in toks {
        match &tok {
            SqlTok::LineComment(_) | SqlTok::BlockComment(_) => {
                if keep_comments {
                    if let SqlTok::BlockComment(c) = &tok {
                        if !out.is_empty() && !out.ends_with(' ') {
                            out.push(' ');
                        }
                        out.push_str(c);
                        out.push(' ');
                    } else if let SqlTok::LineComment(c) = &tok {
                        if !out.is_empty() && !out.ends_with('\n') {
                            out.push('\n');
                        }
                        out.push_str(c);
                        out.push('\n');
                    }
                    prev = Some(tok);
                }
                continue;
            }
            SqlTok::Comma => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push(',');
            }
            SqlTok::Semi => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push(';');
            }
            SqlTok::Dot => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push('.');
            }
            SqlTok::LParen => {
                let keep_space = matches!(
                    &prev,
                    Some(SqlTok::Word(w)) if !is_sql_func_name(w)
                );
                if keep_space && !out.ends_with([' ', '(']) {
                    out.push(' ');
                }
                out.push('(');
            }
            SqlTok::RParen => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push(')');
            }
            SqlTok::Op(op) => {
                if op == "*" && !matches!(prev, Some(SqlTok::LParen | SqlTok::Dot)) {
                    if !out.is_empty() && !out.ends_with([' ', '(', '.', '\n']) {
                        out.push(' ');
                    }
                    out.push('*');
                } else {
                    while out.ends_with(' ') {
                        out.pop();
                    }
                    out.push_str(op);
                }
            }
            SqlTok::Word(s) | SqlTok::Quoted(s) | SqlTok::Number(s) => {
                let need_space = matches!(
                    prev,
                    Some(SqlTok::Word(_) | SqlTok::Quoted(_) | SqlTok::Number(_) | SqlTok::RParen)
                ) || matches!(&prev, Some(SqlTok::Op(o)) if o == "*");
                if need_space && !out.is_empty() && !out.ends_with([' ', '(', '.', '\n']) {
                    out.push(' ');
                }
                out.push_str(s);
            }
        }
        prev = Some(tok);
    }
    out.trim().to_owned()
}

// ---------------------------------------------------------------------------
// Real recursive YAML formatter (order-preserving, multi-doc, indent, sort_keys)
// ---------------------------------------------------------------------------

fn yaml_needs_quotes(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    if s.starts_with(' ')
        || s.ends_with(' ')
        || s.contains('\n')
        || s.contains('\r')
        || s.contains('\t')
    {
        return true;
    }
    if matches!(
        s.to_ascii_lowercase().as_str(),
        "true" | "false" | "null" | "~"
    ) {
        return true;
    }
    if s.parse::<f64>().is_ok() {
        return true;
    }
    let first = s.chars().next().unwrap_or(' ');
    if matches!(
        first,
        '-' | '?'
            | ':'
            | '['
            | ']'
            | '{'
            | '}'
            | ','
            | '&'
            | '*'
            | '#'
            | '|'
            | '>'
            | '\''
            | '"'
            | '%'
            | '@'
            | '`'
            | '!'
    ) {
        return true;
    }
    s.contains(": ") || s.contains(" #") || s.ends_with(':')
}

fn format_yaml_scalar(s: &str) -> String {
    if s.contains('\n') && !s.contains('\r') && !s.ends_with('\n') && s.len() > 24 {
        // Multiline strings that aren't control-laden can still be double-quoted cleanly if short,
        // or quoted uniformly. Double-quoting guarantees exact round-trip!
    }
    if !yaml_needs_quotes(s) {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn format_yaml_key(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::String(s) => format_yaml_scalar(s),
        serde_yaml::Value::Bool(b) => b.to_string(),
        serde_yaml::Value::Number(n) => n.to_string(),
        serde_yaml::Value::Null => "null".to_owned(),
        other => serde_yaml::to_string(other)
            .unwrap_or_default()
            .trim()
            .trim_start_matches("--- ")
            .to_owned(),
    }
}

fn format_yaml_value(
    val: &serde_yaml::Value,
    level: usize,
    indent_w: usize,
    sort_keys: bool,
    out: &mut String,
) {
    let pad = " ".repeat(level * indent_w);
    match val {
        serde_yaml::Value::Null => out.push_str("null"),
        serde_yaml::Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        serde_yaml::Value::Number(n) => out.push_str(&n.to_string()),
        serde_yaml::Value::String(s) => out.push_str(&format_yaml_scalar(s)),
        serde_yaml::Value::Tagged(t) => {
            out.push_str(&t.tag.to_string());
            out.push(' ');
            format_yaml_value(&t.value, level, indent_w, sort_keys, out);
        }
        serde_yaml::Value::Sequence(seq) => {
            if seq.is_empty() {
                out.push_str("[]");
                return;
            }
            for (i, item) in seq.iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                out.push_str(&pad);
                out.push_str("- ");
                match item {
                    serde_yaml::Value::Mapping(m) if !m.is_empty() => {
                        let mut entries: Vec<(&serde_yaml::Value, &serde_yaml::Value)> =
                            m.iter().collect();
                        if sort_keys {
                            entries.sort_by_key(|a| format_yaml_key(a.0));
                        }
                        for (ki, (k, v)) in entries.into_iter().enumerate() {
                            if ki > 0 {
                                out.push('\n');
                                out.push_str(&pad);
                                out.push_str("  ");
                            }
                            out.push_str(&format_yaml_key(k));
                            out.push(':');
                            match v {
                                serde_yaml::Value::Mapping(sub) if !sub.is_empty() => {
                                    out.push('\n');
                                    format_yaml_value(v, level + 2, indent_w, sort_keys, out);
                                }
                                serde_yaml::Value::Sequence(sub) if !sub.is_empty() => {
                                    out.push('\n');
                                    format_yaml_value(v, level + 2, indent_w, sort_keys, out);
                                }
                                _ => {
                                    out.push(' ');
                                    format_yaml_value(v, level + 2, indent_w, sort_keys, out);
                                }
                            }
                        }
                    }
                    serde_yaml::Value::Sequence(sub) if !sub.is_empty() => {
                        out.push('\n');
                        format_yaml_value(item, level + 1, indent_w, sort_keys, out);
                    }
                    _ => {
                        format_yaml_value(item, level + 1, indent_w, sort_keys, out);
                    }
                }
            }
        }
        serde_yaml::Value::Mapping(m) => {
            if m.is_empty() {
                out.push_str("{}");
                return;
            }
            let mut entries: Vec<(&serde_yaml::Value, &serde_yaml::Value)> = m.iter().collect();
            if sort_keys {
                entries.sort_by_key(|a| format_yaml_key(a.0));
            }
            for (i, (k, v)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                out.push_str(&pad);
                out.push_str(&format_yaml_key(k));
                out.push(':');
                match v {
                    serde_yaml::Value::Mapping(sub) if !sub.is_empty() => {
                        out.push('\n');
                        format_yaml_value(v, level + 1, indent_w, sort_keys, out);
                    }
                    serde_yaml::Value::Sequence(sub) if !sub.is_empty() => {
                        out.push('\n');
                        format_yaml_value(v, level + 1, indent_w, sort_keys, out);
                    }
                    _ => {
                        out.push(' ');
                        format_yaml_value(v, level + 1, indent_w, sort_keys, out);
                    }
                }
            }
        }
    }
}

pub(super) fn format_yaml_opts(raw: &str, indent_w: usize, sort_keys: bool) -> Result<Value> {
    if raw.trim().is_empty() {
        return Ok(json!({"text": ""}));
    }
    let mut docs = Vec::new();
    for doc in serde_yaml::Deserializer::from_str(raw) {
        let val = <serde_yaml::Value as serde::Deserialize>::deserialize(doc)
            .map_err(|e| ToolError::field("yaml", e.to_string()))?;
        let mut buf = String::new();
        format_yaml_value(&val, 0, indent_w, sort_keys, &mut buf);
        docs.push(buf);
    }
    if docs.is_empty() {
        return Ok(json!({"text": ""}));
    }
    let formatted = if docs.len() > 1 {
        format!("{}\n", docs.join("\n---\n"))
    } else {
        format!("{}\n", docs[0])
    };
    Ok(json!({"text": formatted, "documents": docs.len()}))
}
