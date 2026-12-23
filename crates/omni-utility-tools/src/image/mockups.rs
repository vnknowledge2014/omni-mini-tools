//! Screenshot studio, macOS/Windows/Browser/Phone/Laptop vector mockups, and syntax-highlighted code snapshot.

use super::helpers::*;
use crate::common::*;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use omni_utility_core::{ExecuteOptions, Result, ToolOutput};
use serde_json::{json, Value};

fn backdrop_gradient(
    name: &str,
    custom_from: Option<&str>,
    custom_to: Option<&str>,
) -> (String, String) {
    if let (Some(f), Some(t)) = (custom_from, custom_to) {
        return (sanitize_svg_color(f), sanitize_svg_color(t));
    }
    match name.to_ascii_lowercase().as_str() {
        "ocean" => ("#0284c7".to_owned(), "#2dd4bf".to_owned()),
        "sunset" => ("#f97316".to_owned(), "#ec4899".to_owned()),
        "midnight" => ("#0f172a".to_owned(), "#312e81".to_owned()),
        "mint" => ("#10b981".to_owned(), "#3b82f6".to_owned()),
        "lavender" => ("#8b5cf6".to_owned(), "#ec4899".to_owned()),
        "peach" => ("#fb7185".to_owned(), "#fbbf24".to_owned()),
        "slate" => ("#1e293b".to_owned(), "#334155".to_owned()),
        other => {
            if other.starts_with('#') || other.starts_with("rgb") {
                let c = sanitize_svg_color(other);
                (c.clone(), c)
            } else {
                ("#6366f1".to_owned(), "#ec4899".to_owned())
            }
        }
    }
}

fn round_bottom_mask(src: &RgbaImage, radius: f64, round_top: bool) -> RgbaImage {
    if radius <= 0.5 {
        return src.clone();
    }
    let (w, h) = src.dimensions();
    let r = radius.min(f64::from(w.min(h)) * 0.5);
    let mut out = src.clone();
    for (x, y, p) in out.enumerate_pixels_mut() {
        let px = f64::from(x) + 0.5;
        let py = f64::from(y) + 0.5;
        let corner = if round_top && px < r && py < r {
            Some((r, r))
        } else if round_top && px > f64::from(w) - r && py < r {
            Some((f64::from(w) - r, r))
        } else if px < r && py > f64::from(h) - r {
            Some((r, f64::from(h) - r))
        } else if px > f64::from(w) - r && py > f64::from(h) - r {
            Some((f64::from(w) - r, f64::from(h) - r))
        } else {
            None
        };
        if let Some((cx, cy)) = corner {
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let cov = (0.5 - (d - r)).clamp(0.0, 1.0);
            p[3] = (f64::from(p[3]) * cov).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

fn soft_shadow_svg(x: f64, y: f64, w: f64, h: f64, rx: f64, enabled: bool) -> String {
    if !enabled {
        return String::new();
    }
    let mut s = String::new();
    for (spread, dy, alpha) in [
        (18.0, 20.0, 0.06),
        (12.0, 14.0, 0.09),
        (7.0, 8.0, 0.12),
        (3.0, 4.0, 0.16),
    ] {
        s.push_str(&format!(
            r##"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="rgba(0,0,0,{alpha:.2})"/>"##,
            x - spread,
            y + dy - spread * 0.4,
            w + spread * 2.0,
            h + spread * 2.0,
            rx + spread * 0.6
        ));
    }
    s
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Plain,
    Keyword,
    StringLit,
    Comment,
    Number,
    TypeName,
    Function,
    Operator,
}

struct CodeTheme {
    bg: Rgba<u8>,
    header_bg: Rgba<u8>,
    gutter: Rgba<u8>,
    plain: Rgba<u8>,
    keyword: Rgba<u8>,
    string_lit: Rgba<u8>,
    comment: Rgba<u8>,
    number: Rgba<u8>,
    type_name: Rgba<u8>,
    function: Rgba<u8>,
    operator: Rgba<u8>,
}

fn code_theme(name: &str) -> CodeTheme {
    match name.to_ascii_lowercase().as_str() {
        "github-light" | "light" => CodeTheme {
            bg: Rgba([255, 255, 255, 255]),
            header_bg: Rgba([246, 248, 250, 255]),
            gutter: Rgba([140, 149, 159, 255]),
            plain: Rgba([31, 35, 40, 255]),
            keyword: Rgba([207, 34, 46, 255]),
            string_lit: Rgba([10, 48, 105, 255]),
            comment: Rgba([110, 119, 129, 255]),
            number: Rgba([5, 80, 174, 255]),
            type_name: Rgba([149, 56, 0, 255]),
            function: Rgba([130, 80, 223, 255]),
            operator: Rgba([5, 80, 174, 255]),
        },
        "dracula" => CodeTheme {
            bg: Rgba([40, 42, 54, 255]),
            header_bg: Rgba([33, 34, 44, 255]),
            gutter: Rgba([98, 114, 164, 255]),
            plain: Rgba([248, 248, 242, 255]),
            keyword: Rgba([255, 121, 198, 255]),
            string_lit: Rgba([241, 250, 140, 255]),
            comment: Rgba([98, 114, 164, 255]),
            number: Rgba([189, 147, 249, 255]),
            type_name: Rgba([139, 233, 253, 255]),
            function: Rgba([80, 250, 123, 255]),
            operator: Rgba([255, 121, 198, 255]),
        },
        "nord" => CodeTheme {
            bg: Rgba([46, 52, 64, 255]),
            header_bg: Rgba([59, 66, 82, 255]),
            gutter: Rgba([76, 86, 106, 255]),
            plain: Rgba([216, 222, 233, 255]),
            keyword: Rgba([129, 161, 193, 255]),
            string_lit: Rgba([163, 190, 140, 255]),
            comment: Rgba([97, 110, 136, 255]),
            number: Rgba([180, 142, 173, 255]),
            type_name: Rgba([143, 188, 187, 255]),
            function: Rgba([136, 192, 208, 255]),
            operator: Rgba([129, 161, 193, 255]),
        },
        "monokai" => CodeTheme {
            bg: Rgba([39, 40, 34, 255]),
            header_bg: Rgba([30, 31, 26, 255]),
            gutter: Rgba([117, 113, 94, 255]),
            plain: Rgba([248, 248, 242, 255]),
            keyword: Rgba([249, 38, 114, 255]),
            string_lit: Rgba([230, 219, 116, 255]),
            comment: Rgba([117, 113, 94, 255]),
            number: Rgba([174, 129, 255, 255]),
            type_name: Rgba([102, 217, 239, 255]),
            function: Rgba([166, 226, 46, 255]),
            operator: Rgba([249, 38, 114, 255]),
        },
        _ => CodeTheme {
            // One Dark
            bg: Rgba([40, 44, 52, 255]),
            header_bg: Rgba([33, 37, 43, 255]),
            gutter: Rgba([92, 99, 112, 255]),
            plain: Rgba([171, 178, 191, 255]),
            keyword: Rgba([198, 120, 221, 255]),
            string_lit: Rgba([152, 195, 121, 255]),
            comment: Rgba([92, 99, 112, 255]),
            number: Rgba([209, 154, 102, 255]),
            type_name: Rgba([229, 192, 123, 255]),
            function: Rgba([97, 175, 239, 255]),
            operator: Rgba([86, 182, 194, 255]),
        },
    }
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "fn" | "let"
            | "mut"
            | "pub"
            | "struct"
            | "enum"
            | "impl"
            | "trait"
            | "match"
            | "if"
            | "else"
            | "for"
            | "while"
            | "loop"
            | "in"
            | "return"
            | "use"
            | "mod"
            | "crate"
            | "self"
            | "Self"
            | "const"
            | "static"
            | "async"
            | "await"
            | "type"
            | "where"
            | "as"
            | "break"
            | "continue"
            | "function"
            | "var"
            | "export"
            | "import"
            | "from"
            | "default"
            | "class"
            | "extends"
            | "new"
            | "try"
            | "catch"
            | "throw"
            | "def"
            | "elif"
            | "pass"
            | "with"
            | "lambda"
            | "yield"
            | "None"
            | "True"
            | "False"
            | "true"
            | "false"
            | "null"
            | "undefined"
            | "interface"
            | "SELECT"
            | "FROM"
            | "WHERE"
            | "INSERT"
            | "INTO"
            | "VALUES"
            | "UPDATE"
            | "select"
            | "insert"
            | "update"
            | "delete"
            | "create"
            | "table"
    )
}

fn tokenize_code_line<'a>(
    line: &'a str,
    lang: &str,
    in_block_comment: &mut bool,
) -> Vec<(TokenKind, &'a str)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let hash_comment = matches!(lang, "python" | "py" | "yaml" | "sh" | "bash" | "toml");

    while i < len {
        if *in_block_comment {
            if let Some(pos) = line[i..].find("*/") {
                let end = i + pos + 2;
                out.push((TokenKind::Comment, &line[i..end]));
                i = end;
                *in_block_comment = false;
            } else {
                out.push((TokenKind::Comment, &line[i..]));
                break;
            }
            continue;
        }
        // Preserve leading/inner whitespace verbatim!
        if bytes[i].is_ascii_whitespace() {
            let start = i;
            while i < len && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            out.push((TokenKind::Plain, &line[start..i]));
            continue;
        }
        if line[i..].starts_with("//")
            || (hash_comment && bytes[i] == b'#')
            || line[i..].starts_with("--")
        {
            out.push((TokenKind::Comment, &line[i..]));
            break;
        }
        if line[i..].starts_with("/*") {
            if let Some(pos) = line[i + 2..].find("*/") {
                let end = i + 2 + pos + 2;
                out.push((TokenKind::Comment, &line[i..end]));
                i = end;
            } else {
                out.push((TokenKind::Comment, &line[i..]));
                *in_block_comment = true;
                break;
            }
            continue;
        }
        if line[i..].starts_with("<!--") {
            if let Some(pos) = line[i + 4..].find("-->") {
                let end = i + 4 + pos + 3;
                out.push((TokenKind::Comment, &line[i..end]));
                i = end;
            } else {
                out.push((TokenKind::Comment, &line[i..]));
                break;
            }
            continue;
        }
        if matches!(bytes[i], b'"' | b'\'' | b'`') {
            let q = bytes[i];
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                } else if bytes[i] == q {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            out.push((TokenKind::StringLit, &line[start..i]));
            continue;
        }
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            out.push((TokenKind::Number, &line[start..i]));
            continue;
        }
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &line[start..i];
            let mut look = i;
            while look < len && bytes[look] == b' ' {
                look += 1;
            }
            let kind = if is_keyword(word) {
                TokenKind::Keyword
            } else if look < len
                && (bytes[look] == b'(' || (bytes[look] == b'!' && !word.is_empty()))
            {
                TokenKind::Function
            } else if word.starts_with(|c: char| c.is_ascii_uppercase()) {
                TokenKind::TypeName
            } else {
                TokenKind::Plain
            };
            out.push((kind, word));
            continue;
        }
        // HTML tags or operators
        if bytes[i] == b'<' && lang == "html" {
            let start = i;
            i += 1;
            if i < len && bytes[i] == b'/' {
                i += 1;
            }
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
                i += 1;
            }
            out.push((TokenKind::Keyword, &line[start..i]));
            continue;
        }
        let ch_len = line[i..].chars().next().map_or(1, char::len_utf8);
        let tok = &line[i..i + ch_len];
        let kind = if tok.chars().all(|c| "+-*/=<>!&|^%~?:".contains(c)) {
            TokenKind::Operator
        } else {
            TokenKind::Plain
        };
        out.push((kind, tok));
        i += ch_len;
    }
    out
}

pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let format = input_format(input, "png");
    let quality = input_quality(input, 85);
    let lossless = input_lossless(input);
    let custom_bg = str_field(input, &["background", "bg"]).and_then(|s| parse_color(s, 255));

    if slug == "chup-anh-ma-nguon" {
        let code = str_field(input, &["code", "text"])
            .unwrap_or("fn main() {\n    println!(\"Xin chào Omni Utility!\");\n}\n");
        let lang = str_field(input, &["language", "lang"]).unwrap_or("auto");
        let theme_name = str_field(input, &["theme"]).unwrap_or("one-dark");
        let theme = code_theme(theme_name);
        let title = str_field(input, &["title", "filename"]).unwrap_or("snippet.rs");
        let show_lines = bool_or(input, "line_numbers", true);
        let pad = u64_or(input, "padding", 44).clamp(0, 160) as u32;
        let font_size = f64_or(input, "font_size", 15.0).clamp(10.0, 28.0) as f32;
        let line_h = (font_size * 1.55).round() as u32;
        let (grad_from, grad_to) = backdrop_gradient(
            str_field(input, &["background", "gradient"]).unwrap_or("midnight"),
            str_field(input, &["from"]),
            str_field(input, &["to"]),
        );

        let raw_lines: Vec<String> = code
            .replace("\r\n", "\n")
            .lines()
            .map(|l| l.replace('\t', "    "))
            .collect();
        let raw_lines = if raw_lines.is_empty() {
            vec![String::new()]
        } else {
            raw_lines
        };

        let mono = MONO_FONT.as_ref().or(NOTO_FONT.as_ref());
        let char_w = mono
            .map_or(font_size * 0.6, |f| measure_text(f, font_size, "M").0)
            .max(5.0);
        let gutter_chars = if show_lines {
            raw_lines.len().to_string().len().max(2) + 3
        } else {
            0
        };
        let max_cols = raw_lines
            .iter()
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(20)
            .clamp(24, 160);
        let req_w = input
            .get("width")
            .and_then(Value::as_u64)
            .map(|v| v.clamp(240, 4096) as u32);
        let inner_pad_x = 24u32;
        let header_h = 44u32;
        let auto_card_w =
            ((max_cols + gutter_chars) as f32 * char_w).ceil() as u32 + inner_pad_x * 2;
        let card_w = req_w
            .map(|w| w.saturating_sub(pad * 2).max(200))
            .unwrap_or_else(|| auto_card_w.clamp(380, 2200));
        let card_h = header_h + 18 + (raw_lines.len() as u32 * line_h) + 22;
        let total_w = (card_w + pad * 2).clamp(240, 4096);
        let total_h = (card_h + pad * 2).clamp(160, 8192);

        let card_bg = format!("#{:02x}{:02x}{:02x}", theme.bg[0], theme.bg[1], theme.bg[2]);
        let hdr_bg = format!(
            "#{:02x}{:02x}{:02x}",
            theme.header_bg[0], theme.header_bg[1], theme.header_bg[2]
        );
        let title_col = if theme_name == "github-light" || theme_name == "light" {
            "#475569"
        } else {
            "#94a3b8"
        };
        let shadow = soft_shadow_svg(
            f64::from(pad),
            f64::from(pad),
            f64::from(card_w),
            f64::from(card_h),
            14.0,
            pad >= 12,
        );
        let esc_title = html_escape(title);
        let cx = f64::from(pad);
        let cy = f64::from(pad);
        let mut svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{total_w}" height="{total_h}" viewBox="0 0 {total_w} {total_h}">
  <defs>
    <linearGradient id="bg" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="{grad_from}"/>
      <stop offset="100%" stop-color="{grad_to}"/>
    </linearGradient>
    <clipPath id="cardClip"><rect x="{cx:.1}" y="{cy:.1}" width="{card_w}" height="{card_h}" rx="14"/></clipPath>
  </defs>
  <rect width="{total_w}" height="{total_h}" fill="url(#bg)"/>
  {shadow}
  <g clip-path="url(#cardClip)">
    <rect x="{cx:.1}" y="{cy:.1}" width="{card_w}" height="{card_h}" fill="{card_bg}"/>
    <rect x="{cx:.1}" y="{cy:.1}" width="{card_w}" height="{header_h}" fill="{hdr_bg}"/>
    <circle cx="{c1x:.1}" cy="{cy_dot:.1}" r="6" fill="#ff5f56"/>
    <circle cx="{c2x:.1}" cy="{cy_dot:.1}" r="6" fill="#ffbd2e"/>
    <circle cx="{c3x:.1}" cy="{cy_dot:.1}" r="6" fill="#27c93f"/>
    <text x="{tx:.1}" y="{ty:.1}" text-anchor="middle" font-family="Noto Sans" font-size="13" fill="{title_col}">{esc_title}</text>
  </g>
  <rect x="{cx:.1}" y="{cy:.1}" width="{card_w}" height="{card_h}" rx="14" fill="none" stroke="rgba(255,255,255,0.12)" stroke-width="1"/>
</svg>"##,
            c1x = cx + 22.0,
            c2x = cx + 42.0,
            c3x = cx + 62.0,
            cy_dot = cy + f64::from(header_h) * 0.5,
            tx = cx + f64::from(card_w) * 0.5,
            ty = cy + f64::from(header_h) * 0.5 + 4.5
        );
        let _ = &mut svg;
        let mut canvas = render_svg_str(&svg, Some(total_w), Some(total_h), None)?;

        let eff_lang = if lang == "auto" {
            if code.contains("fn ") || code.contains("let mut ") || code.contains("println!") {
                "rust"
            } else if code.contains("def ") || code.contains("import ") && !code.contains(';') {
                "python"
            } else if code.contains("<div") || code.contains("<svg") || code.contains("<!DOCTYPE") {
                "html"
            } else {
                "js"
            }
        } else {
            lang
        };

        let mut in_block_comment = false;
        let code_start_x = (pad + inner_pad_x) as f32;
        let code_start_y = (pad + header_h + 16) as f32;
        let max_code_x = (pad + card_w - inner_pad_x) as f32;

        if let Some(font) = mono {
            for (row_idx, line) in raw_lines.iter().enumerate() {
                let y = code_start_y + row_idx as f32 * line_h as f32;
                if y + line_h as f32 > (pad + card_h) as f32 {
                    break;
                }
                let mut x = code_start_x;
                if show_lines {
                    let num_str = format!(
                        "{:>width$}   ",
                        row_idx + 1,
                        width = gutter_chars.saturating_sub(3)
                    );
                    draw_text_alpha(&mut canvas, font, theme.gutter, x, y, font_size, &num_str);
                    x += gutter_chars as f32 * char_w;
                }
                for (kind, tok) in tokenize_code_line(line, eff_lang, &mut in_block_comment) {
                    if x >= max_code_x {
                        break;
                    }
                    let col = match kind {
                        TokenKind::Plain => theme.plain,
                        TokenKind::Keyword => theme.keyword,
                        TokenKind::StringLit => theme.string_lit,
                        TokenKind::Comment => theme.comment,
                        TokenKind::Number => theme.number,
                        TokenKind::TypeName => theme.type_name,
                        TokenKind::Function => theme.function,
                        TokenKind::Operator => theme.operator,
                    };
                    if !tok.trim().is_empty() {
                        draw_text_alpha(&mut canvas, font, col, x, y, font_size, tok);
                    }
                    x += tok.chars().count() as f32 * char_w;
                }
            }
        }

        let artifact = art_with_options(
            &DynamicImage::ImageRgba8(canvas),
            "code",
            &format,
            quality,
            custom_bg,
            lossless,
            false,
        )?;
        return Ok(ToolOutput {
            result: json!({
                "width": total_w,
                "height": total_h,
                "lines": raw_lines.len(),
                "language": eff_lang,
                "theme": theme_name,
            }),
            artifacts: vec![artifact],
            warnings: vec![],
        });
    }

    // 6 Mockup & Studio tools
    let img = load(input, opts)?;
    let (iw, ih) = img.dimensions();
    let pad = u64_or(input, "padding", 56).clamp(0, 256) as u32;
    let theme = str_field(input, &["theme"]).unwrap_or("dark");
    let is_dark = theme != "light";
    let shadow = bool_or(input, "shadow", true);
    let transparent_bg = str_field(input, &["background", "bg"]) == Some("transparent")
        || bool_or(input, "transparent", false);
    let (grad_from, grad_to) = backdrop_gradient(
        str_field(input, &["background", "bg", "gradient"]).unwrap_or(match slug {
            "studio-anh-chup-man-hinh" => "ocean",
            "khung-cua-so-macos" => "lavender",
            "khung-cua-so-windows" => "slate",
            "mockup-trinh-duyet" => "mint",
            "mockup-dien-thoai" => "sunset",
            _ => "midnight",
        }),
        str_field(input, &["from"]),
        str_field(input, &["to"]),
    );

    let bg_rect = if transparent_bg {
        String::new()
    } else {
        format!(
            r##"<defs><linearGradient id="mbg" x1="0%" y1="0%" x2="100%" y2="100%"><stop offset="0%" stop-color="{grad_from}"/><stop offset="100%" stop-color="{grad_to}"/></linearGradient></defs><rect width="100%" height="100%" fill="url(#mbg)"/>"##
        )
    };

    let (total_w, total_h, inner_x, inner_y, masked_img, svg) = match slug {
        "studio-anh-chup-man-hinh" => {
            let radius = f64_or(input, "radius", 14.0).clamp(0.0, 64.0);
            let scale = f64_or(input, "scale", 1.0).clamp(0.5, 2.0);
            let sw = ((f64::from(iw) * scale).round() as u32).clamp(1, 4096);
            let sh = ((f64::from(ih) * scale).round() as u32).clamp(1, 4096);
            let scaled = if (sw, sh) != (iw, ih) {
                img.resize_exact(sw, sh, FilterType::Lanczos3)
            } else {
                img.clone()
            };
            let win = str_field(input, &["window"]).unwrap_or("none");
            let bar = if win == "none" { 0 } else { 36 };
            let fw = sw;
            let fh = sh + bar;
            let tw = fw + pad * 2;
            let th = fh + pad * 2;
            let shdw = soft_shadow_svg(
                f64::from(pad),
                f64::from(pad),
                f64::from(fw),
                f64::from(fh),
                radius,
                shadow,
            );
            let frame_svg = if win == "macos" {
                let bar_fill = if is_dark { "#1f2937" } else { "#f3f4f6" };
                format!(
                    r##"<rect x="{px}" y="{py}" width="{fw}" height="{fh}" rx="{radius}" fill="{bar_fill}"/><circle cx="{c1}" cy="{cy}" r="6" fill="#ff5f56"/><circle cx="{c2}" cy="{cy}" r="6" fill="#ffbd2e"/><circle cx="{c3}" cy="{cy}" r="6" fill="#27c93f"/>"##,
                    px = pad,
                    py = pad,
                    c1 = pad + 18,
                    c2 = pad + 38,
                    c3 = pad + 58,
                    cy = pad + 18
                )
            } else {
                String::new()
            };
            let masked = round_bottom_mask(&scaled.to_rgba8(), radius, win == "none");
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{tw}" height="{th}" viewBox="0 0 {tw} {th}">{bg_rect}{shdw}{frame_svg}</svg>"##
            );
            (tw, th, pad, pad + bar, masked, svg)
        }
        "khung-cua-so-macos" => {
            let radius = f64_or(input, "radius", 12.0).clamp(4.0, 48.0);
            let bar = 40u32;
            let tw = iw + pad * 2;
            let th = ih + bar + pad * 2;
            let bar_col = if is_dark { "#1f2937" } else { "#f3f4f6" };
            let border_col = if is_dark {
                "rgba(255,255,255,0.14)"
            } else {
                "rgba(0,0,0,0.12)"
            };
            let title_col = if is_dark { "#d1d5db" } else { "#374151" };
            let title = html_escape(str_field(input, &["title"]).unwrap_or("Omni Utility Studio"));
            let shdw = soft_shadow_svg(
                f64::from(pad),
                f64::from(pad),
                f64::from(iw),
                f64::from(ih + bar),
                radius,
                shadow,
            );
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{tw}" height="{th}" viewBox="0 0 {tw} {th}">{bg_rect}{shdw}<rect x="{pad}" y="{pad}" width="{iw}" height="{fh}" rx="{radius}" fill="{bar_col}" stroke="{border_col}" stroke-width="1"/><circle cx="{c1}" cy="{cy}" r="6.5" fill="#ff5f56"/><circle cx="{c2}" cy="{cy}" r="6.5" fill="#ffbd2e"/><circle cx="{c3}" cy="{cy}" r="6.5" fill="#27c93f"/><text x="{tx:.1}" y="{ty:.1}" text-anchor="middle" font-family="Noto Sans" font-weight="bold" font-size="13" fill="{title_col}">{title}</text></svg>"##,
                fh = ih + bar,
                c1 = pad + 20,
                c2 = pad + 42,
                c3 = pad + 64,
                cy = pad + 20,
                tx = f64::from(pad) + f64::from(iw) * 0.5,
                ty = f64::from(pad) + 24.5
            );
            let masked = round_bottom_mask(&img.to_rgba8(), radius, false);
            (tw, th, pad, pad + bar, masked, svg)
        }
        "khung-cua-so-windows" => {
            let radius = f64_or(input, "radius", 8.0).clamp(0.0, 24.0);
            let bar = 38u32;
            let tw = iw + pad * 2;
            let th = ih + bar + pad * 2;
            let bar_col = if is_dark { "#202020" } else { "#f3f3f3" };
            let fg_col = if is_dark { "#e5e7eb" } else { "#1f2937" };
            let border_col = if is_dark {
                "rgba(255,255,255,0.16)"
            } else {
                "rgba(0,0,0,0.15)"
            };
            let title = html_escape(str_field(input, &["title"]).unwrap_or("Application"));
            let shdw = soft_shadow_svg(
                f64::from(pad),
                f64::from(pad),
                f64::from(iw),
                f64::from(ih + bar),
                radius,
                shadow,
            );
            let rx_right = pad + iw;
            let by = pad + 19;
            let min_x = rx_right.saturating_sub(112);
            let max_x = rx_right.saturating_sub(72);
            let cls_x = rx_right.saturating_sub(32);
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{tw}" height="{th}" viewBox="0 0 {tw} {th}">{bg_rect}{shdw}<rect x="{pad}" y="{pad}" width="{iw}" height="{fh}" rx="{radius}" fill="{bar_col}" stroke="{border_col}" stroke-width="1"/><text x="{tx}" y="{ty}" font-family="Noto Sans" font-size="13" fill="{fg_col}">{title}</text><line x1="{min_x}" y1="{by}" x2="{min_x2}" y2="{by}" stroke="{fg_col}" stroke-width="1.5"/><rect x="{max_x}" y="{max_y}" width="10" height="10" rx="1" fill="none" stroke="{fg_col}" stroke-width="1.5"/><line x1="{cls_x}" y1="{cy1}" x2="{cls_x2}" y2="{cy2}" stroke="{fg_col}" stroke-width="1.6"/><line x1="{cls_x2}" y1="{cy1}" x2="{cls_x}" y2="{cy2}" stroke="{fg_col}" stroke-width="1.6"/></svg>"##,
                fh = ih + bar,
                tx = pad + 16,
                ty = pad + 24,
                min_x2 = min_x + 10,
                max_y = by - 5,
                cls_x2 = cls_x + 10,
                cy1 = by - 5,
                cy2 = by + 5
            );
            let masked = round_bottom_mask(&img.to_rgba8(), radius, false);
            (tw, th, pad, pad + bar, masked, svg)
        }
        "mockup-trinh-duyet" => {
            let radius = f64_or(input, "radius", 12.0).clamp(4.0, 32.0);
            let bar = 52u32;
            let tw = iw + pad * 2;
            let th = ih + bar + pad * 2;
            let bar_col = if is_dark { "#1e293b" } else { "#f8fafc" };
            let pill_col = if is_dark { "#0f172a" } else { "#e2e8f0" };
            let url_col = if is_dark { "#94a3b8" } else { "#475569" };
            let url_text =
                html_escape(str_field(input, &["url", "title"]).unwrap_or("https://example.com"));
            let pill_x = pad + 92;
            let pill_w = iw.saturating_sub(116).max(60);
            let shdw = soft_shadow_svg(
                f64::from(pad),
                f64::from(pad),
                f64::from(iw),
                f64::from(ih + bar),
                radius,
                shadow,
            );
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{tw}" height="{th}" viewBox="0 0 {tw} {th}">{bg_rect}{shdw}<rect x="{pad}" y="{pad}" width="{iw}" height="{fh}" rx="{radius}" fill="{bar_col}" stroke="rgba(255,255,255,0.12)" stroke-width="1"/><circle cx="{c1}" cy="{cy}" r="6" fill="#ff5f56"/><circle cx="{c2}" cy="{cy}" r="6" fill="#ffbd2e"/><circle cx="{c3}" cy="{cy}" r="6" fill="#27c93f"/><rect x="{pill_x}" y="{py}" width="{pill_w}" height="28" rx="14" fill="{pill_col}"/><text x="{ux:.1}" y="{uy}" text-anchor="middle" font-family="Noto Sans" font-size="12" fill="{url_col}">{url_text}</text></svg>"##,
                fh = ih + bar,
                c1 = pad + 20,
                c2 = pad + 40,
                c3 = pad + 60,
                cy = pad + 26,
                py = pad + 12,
                ux = f64::from(pill_x) + f64::from(pill_w) * 0.5,
                uy = pad + 30
            );
            let masked = round_bottom_mask(&img.to_rgba8(), radius, false);
            (tw, th, pad, pad + bar, masked, svg)
        }
        "mockup-dien-thoai" => {
            let bezel = (iw / 18).clamp(14, 36);
            let top_chin = (bezel * 2).max(34);
            let bot_chin = (bezel * 2).max(34);
            let fw = iw + bezel * 2;
            let fh = ih + top_chin + bot_chin;
            let outer_rx = f64::from(bezel) * 2.2;
            let inner_rx = f64::from(bezel) * 1.4;
            let tw = fw + pad * 2;
            let th = fh + pad * 2;
            let body_col = sanitize_svg_color(
                str_field(input, &["device_color", "color"]).unwrap_or(if is_dark {
                    "#111827"
                } else {
                    "#e2e8f0"
                }),
            );
            let rim_col = if is_dark { "#374151" } else { "#94a3b8" };
            let island_w = (iw / 3).clamp(12, 150).min(fw.saturating_sub(8).max(4));
            let island_h = (top_chin / 2).clamp(14, 26);
            let island_x = pad + (fw / 2).saturating_sub(island_w / 2);
            let island_y = pad + (top_chin / 2).saturating_sub(island_h / 2);
            let home_w = (iw / 3).clamp(16, 160).min(fw.saturating_sub(8).max(4));
            let home_x = pad + (fw / 2).saturating_sub(home_w / 2);
            let home_y = pad + fh.saturating_sub(bot_chin / 2 + 2);
            let shdw = soft_shadow_svg(
                f64::from(pad),
                f64::from(pad),
                f64::from(fw),
                f64::from(fh),
                outer_rx,
                shadow,
            );
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{tw}" height="{th}" viewBox="0 0 {tw} {th}">{bg_rect}{shdw}<rect x="{btn_l}" y="{by1}" width="5" height="34" rx="2" fill="{rim_col}"/><rect x="{btn_r}" y="{by2}" width="5" height="48" rx="2" fill="{rim_col}"/><rect x="{pad}" y="{pad}" width="{fw}" height="{fh}" rx="{outer_rx:.1}" fill="{body_col}" stroke="{rim_col}" stroke-width="3"/><rect x="{island_x}" y="{island_y}" width="{island_w}" height="{island_h}" rx="{irx:.1}" fill="#030712"/><circle cx="{cam_x}" cy="{cam_y}" r="4" fill="#1e293b"/><rect x="{home_x}" y="{home_y}" width="{home_w}" height="4" rx="2" fill="{rim_col}"/></svg>"##,
                btn_l = pad.saturating_sub(4),
                by1 = pad + fh / 4,
                btn_r = pad + fw - 1,
                by2 = pad + fh / 3,
                irx = f64::from(island_h) * 0.5,
                cam_x = island_x + island_w - island_h / 2,
                cam_y = island_y + island_h / 2
            );
            let masked = round_bottom_mask(&img.to_rgba8(), inner_rx, true);
            (tw, th, pad + bezel, pad + top_chin, masked, svg)
        }
        _ => {
            // mockup-laptop
            let bezel = (iw / 28).clamp(16, 40);
            let top_bezel = (bezel + 12).max(28);
            let lid_w = iw + bezel * 2;
            let lid_h = ih + top_bezel + bezel;
            let base_extra = (lid_w / 10).clamp(24, 96);
            let base_w = lid_w + base_extra * 2;
            let base_h = (lid_h / 12).clamp(18, 42);
            let tw = base_w + pad * 2;
            let th = lid_h + base_h + pad * 2;
            let lid_x = pad + base_extra;
            let lid_y = pad;
            let base_x = pad;
            let base_y = pad + lid_h - 2;
            let lid_col = if is_dark { "#111827" } else { "#1f2937" };
            let deck_col = sanitize_svg_color(
                str_field(input, &["device_color", "color"]).unwrap_or(if is_dark {
                    "#475569"
                } else {
                    "#cbd5e1"
                }),
            );
            let lip_w = base_w / 6;
            let lip_x = pad + base_w / 2 - lip_w / 2;
            let shdw = soft_shadow_svg(
                f64::from(base_x),
                f64::from(base_y),
                f64::from(base_w),
                f64::from(base_h),
                10.0,
                shadow,
            );
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{tw}" height="{th}" viewBox="0 0 {tw} {th}">{bg_rect}{shdw}<rect x="{lid_x}" y="{lid_y}" width="{lid_w}" height="{lid_h}" rx="14" fill="{lid_col}" stroke="#64748b" stroke-width="2"/><circle cx="{cam_x}" cy="{cam_y}" r="3.5" fill="#334155"/><circle cx="{cam_x}" cy="{cam_y}" r="1.5" fill="#22c55e"/><rect x="{base_x}" y="{base_y}" width="{base_w}" height="{base_h}" rx="8" fill="{deck_col}"/><rect x="{lip_x}" y="{base_y}" width="{lip_w}" height="6" rx="3" fill="#334155"/></svg>"##,
                cam_x = lid_x + lid_w / 2,
                cam_y = lid_y + top_bezel / 2
            );
            let masked = round_bottom_mask(&img.to_rgba8(), 6.0, true);
            (tw, th, lid_x + bezel, lid_y + top_bezel, masked, svg)
        }
    };

    let mut canvas = render_svg_str(&svg, Some(total_w), Some(total_h), None)?;
    overlay_alpha(&mut canvas, &masked_img, inner_x as i32, inner_y as i32);
    let artifact = art_with_options(
        &DynamicImage::ImageRgba8(canvas),
        "mockup",
        &format,
        quality,
        custom_bg,
        lossless,
        false,
    )?;
    Ok(ToolOutput {
        result: json!({"width": total_w, "height": total_h, "theme": theme}),
        artifacts: vec![artifact],
        warnings: vec![],
    })
}
