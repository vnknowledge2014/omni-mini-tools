//! 17 developer & text codecs (Base64, Base32, Hex 0x/:, Bin/Oct/ASCII, CodePoint, Unicode surrogates, URL, HTML5 150+, ROT13/ROT47, Morse, Regex).

use crate::common::*;
use base64::Engine as _;
use omni_utility_core::{ErrorCode, Result, ToolError, ToolOutput};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::LazyLock;
use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;

static RE_HTML_ENTITY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"&(#[xX][0-9A-Fa-f]+|#\d+|[A-Za-z][A-Za-z0-9]*);").expect("regex")
});

pub(super) fn codec_spec(slug: &str) -> Option<(&'static str, &'static str)> {
    Some(match slug {
        "ma-hoa-base64" => ("base64", "enc"),
        "giai-ma-base64" => ("base64", "dec"),
        "ma-hoa-base32" => ("base32", "enc"),
        "van-ban-sang-hex" => ("hex", "enc"),
        "hex-sang-van-ban" => ("hex", "dec"),
        "chuyen-van-ban-nhi-phan" => ("binary", "enc"),
        "chuyen-van-ban-bat-phan" => ("octal", "enc"),
        "chuyen-ma-ascii" => ("ascii", "enc"),
        "chuyen-code-point" => ("codepoint", "enc"),
        "thoat-ky-tu-unicode" => ("unicode", "enc"),
        "ma-hoa-url" => ("url", "enc"),
        "giai-ma-url" => ("url", "dec"),
        "ma-hoa-thuc-the-html" => ("html", "enc"),
        "giai-ma-thuc-the-html" => ("html", "dec"),
        "ma-hoa-rot13" => ("rot13", "enc"),
        "ma-morse" => ("morse", "enc"),
        "thoat-ky-tu-regex" => ("regex", "enc"),
        _ => return None,
    })
}

fn decode_unicode_escapes(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();

    let take_hex4 = |iter: &mut std::iter::Peekable<std::str::Chars<'_>>| -> Option<u32> {
        let mut h = String::with_capacity(4);
        for _ in 0..4 {
            match iter.peek().copied() {
                Some(c) if c.is_ascii_hexdigit() => {
                    h.push(c);
                    iter.next();
                }
                _ => return None,
            }
        }
        u32::from_str_radix(&h, 16).ok()
    };

    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.peek().copied() {
            Some('u') => {
                chars.next();
                if chars.peek() == Some(&'{') {
                    chars.next();
                    let mut h = String::new();
                    while let Some(ch) = chars.peek().copied() {
                        chars.next();
                        if ch == '}' {
                            break;
                        }
                        h.push(ch);
                    }
                    if let Some(ch) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) {
                        out.push(ch);
                    } else {
                        out.push('\u{FFFD}');
                    }
                } else if let Some(n) = take_hex4(&mut chars) {
                    // Pair UTF-16 high surrogate (0xD800..=0xDBFF) + low surrogate \uDC00..=\uDFFF!
                    if (0xD800..=0xDBFF).contains(&n) {
                        let mut matched_pair = false;
                        let mut clone_it = chars.clone();
                        if clone_it.next() == Some('\\') && clone_it.next() == Some('u') {
                            if let Some(lo) = take_hex4(&mut clone_it) {
                                if (0xDC00..=0xDFFF).contains(&lo) {
                                    let cp = 0x10000 + (((n - 0xD800) << 10) | (lo - 0xDC00));
                                    if let Some(ch) = char::from_u32(cp) {
                                        out.push(ch);
                                        chars = clone_it;
                                        matched_pair = true;
                                    }
                                }
                            }
                        }
                        if !matched_pair {
                            out.push('\u{FFFD}');
                        }
                    } else {
                        out.push(char::from_u32(n).unwrap_or('\u{FFFD}'));
                    }
                } else {
                    out.push_str("\\u");
                }
            }
            Some('U') => {
                chars.next();
                let h: String = chars.by_ref().take(8).collect();
                if let Some(ch) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) {
                    out.push(ch);
                } else {
                    out.push('\u{FFFD}');
                }
            }
            Some('x') => {
                chars.next();
                let h: String = chars.by_ref().take(2).collect();
                if let Some(ch) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) {
                    out.push(ch);
                } else {
                    out.push_str("\\x");
                    out.push_str(&h);
                }
            }
            Some('n') => {
                chars.next();
                out.push('\n');
            }
            Some('r') => {
                chars.next();
                out.push('\r');
            }
            Some('t') => {
                chars.next();
                out.push('\t');
            }
            Some('\\') => {
                chars.next();
                out.push('\\');
            }
            Some('"') => {
                chars.next();
                out.push('"');
            }
            Some('\'') => {
                chars.next();
                out.push('\'');
            }
            _ => out.push('\\'),
        }
    }
    out
}

fn decode_codepoints(text: &str) -> Result<String> {
    let mut out = String::new();
    for raw_tok in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        let tok = raw_tok.trim();
        if tok.is_empty() {
            continue;
        }
        let cp = if let Some(h) = tok
            .strip_prefix("U+")
            .or_else(|| tok.strip_prefix("u+"))
            .or_else(|| tok.strip_prefix("0x"))
            .or_else(|| tok.strip_prefix("0X"))
        {
            u32::from_str_radix(h, 16).map_err(|_| {
                ToolError::new(
                    ErrorCode::DecodeError,
                    format!("codepoint không hợp lệ: {tok}"),
                )
            })?
        } else if tok.starts_with("\\u{") && tok.ends_with('}') {
            u32::from_str_radix(&tok[3..tok.len() - 1], 16).map_err(|_| {
                ToolError::new(
                    ErrorCode::DecodeError,
                    format!("codepoint không hợp lệ: {tok}"),
                )
            })?
        } else if tok.chars().all(|c| c.is_ascii_hexdigit()) {
            u32::from_str_radix(tok, 16).map_err(|_| {
                ToolError::new(
                    ErrorCode::DecodeError,
                    format!("codepoint không hợp lệ: {tok}"),
                )
            })?
        } else {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                format!("codepoint không hợp lệ: {tok}"),
            ));
        };
        let ch = char::from_u32(cp).ok_or_else(|| {
            ToolError::new(
                ErrorCode::DecodeError,
                format!("codepoint ngoài phạm vi: {tok}"),
            )
        })?;
        out.push(ch);
    }
    Ok(out)
}

pub(super) fn codec(op: &str, dir: &str, input: &Value) -> Result<ToolOutput> {
    let text = text(input)?;
    let mode_lc = str_field(input, &["mode", "op", "direction", "action"])
        .unwrap_or("")
        .to_ascii_lowercase();
    let decode = dir == "dec"
        || matches!(op, "decode" | "dec")
        || bool_or(input, "decode", false)
        || bool_or(input, "reverse", false)
        || matches!(mode_lc.as_str(), "decode" | "dec" | "unescape" | "reverse");
    let value = match op {
        "base64" => {
            if decode {
                let raw = text.trim();
                let raw = raw
                    .strip_prefix("data:")
                    .and_then(|s| s.split_once(','))
                    .map_or(raw, |(_, b)| b);
                let bytes = if bool_or(input, "url_safe", false) {
                    base64::engine::general_purpose::URL_SAFE_NO_PAD
                        .decode(raw.trim_end_matches('='))
                } else {
                    decode_base64(raw).map_err(|e| {
                        base64::DecodeError::InvalidByte(
                            0,
                            e.message.as_bytes().first().copied().unwrap_or(b'?'),
                        )
                    })
                }
                .or_else(|_| decode_base64(raw).map_err(|_| base64::DecodeError::InvalidPadding))
                .map_err(|e| {
                    ToolError::new(ErrorCode::DecodeError, format!("base64 không hợp lệ: {e}"))
                })?;
                String::from_utf8_lossy(&bytes).into_owned()
            } else if bool_or(input, "url_safe", false) {
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(text.as_bytes())
            } else {
                b64(text.as_bytes())
            }
        }
        "base32" => {
            if decode {
                let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
                let upper = cleaned.to_ascii_uppercase();
                let unpadded = upper.trim_end_matches('=');
                let bytes = data_encoding::BASE32_NOPAD
                    .decode(unpadded.as_bytes())
                    .map_err(|e| {
                        ToolError::new(ErrorCode::DecodeError, format!("base32 không hợp lệ: {e}"))
                    })?;
                String::from_utf8_lossy(&bytes).into_owned()
            } else {
                data_encoding::BASE32.encode(text.as_bytes())
            }
        }
        "hex" => {
            if decode {
                let cleaned = text
                    .replace("0x", "")
                    .replace("0X", "")
                    .replace("\\x", "")
                    .replace("\\X", "");
                let clean: String = cleaned
                    .chars()
                    .filter(|c| !c.is_whitespace() && !matches!(c, ':' | '-' | ',' | ';'))
                    .collect();
                let bytes = hex::decode(clean).map_err(|e| {
                    ToolError::new(ErrorCode::DecodeError, format!("hex không hợp lệ: {e}"))
                })?;
                String::from_utf8_lossy(&bytes).into_owned()
            } else {
                let sep = str_field(input, &["separator"]).unwrap_or(" ");
                let upper = bool_or(input, "uppercase", false);
                let prefix = if bool_or(input, "prefix_0x", false) {
                    "0x"
                } else {
                    ""
                };
                text.bytes()
                    .map(|b| {
                        if upper {
                            format!("{prefix}{b:02X}")
                        } else {
                            format!("{prefix}{b:02x}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(sep)
            }
        }
        "binary" => {
            if decode {
                let mut bytes = Vec::new();
                if text.split_whitespace().count() > 1 {
                    for part in text.split_whitespace() {
                        let p = part.strip_prefix("0b").unwrap_or(part);
                        let b = u8::from_str_radix(p, 2).map_err(|_| {
                            ToolError::new(ErrorCode::DecodeError, "chuỗi nhị phân không hợp lệ")
                        })?;
                        bytes.push(b);
                    }
                } else {
                    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
                    for chunk in clean.as_bytes().chunks(8) {
                        let s = std::str::from_utf8(chunk).unwrap_or("");
                        let b = u8::from_str_radix(s, 2).map_err(|_| {
                            ToolError::new(ErrorCode::DecodeError, "chuỗi nhị phân không hợp lệ")
                        })?;
                        bytes.push(b);
                    }
                }
                String::from_utf8_lossy(&bytes).into_owned()
            } else {
                let sep = str_field(input, &["separator"]).unwrap_or(" ");
                text.bytes()
                    .map(|b| format!("{b:08b}"))
                    .collect::<Vec<_>>()
                    .join(sep)
            }
        }
        "octal" => {
            if decode {
                let mut bytes = Vec::new();
                if text.split_whitespace().count() > 1 {
                    for part in text.split_whitespace() {
                        let p = part.strip_prefix("0o").unwrap_or(part);
                        let b = u8::from_str_radix(p, 8).map_err(|_| {
                            ToolError::new(ErrorCode::DecodeError, "chuỗi bát phân không hợp lệ")
                        })?;
                        bytes.push(b);
                    }
                } else {
                    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
                    for chunk in clean.as_bytes().chunks(3) {
                        let s = std::str::from_utf8(chunk).unwrap_or("");
                        let b = u8::from_str_radix(s, 8).map_err(|_| {
                            ToolError::new(ErrorCode::DecodeError, "chuỗi bát phân không hợp lệ")
                        })?;
                        bytes.push(b);
                    }
                }
                String::from_utf8_lossy(&bytes).into_owned()
            } else {
                text.bytes()
                    .map(|b| format!("{b:03o}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
        "ascii" => {
            if decode {
                let mut out = String::new();
                for part in text.split(|c: char| !c.is_ascii_digit()) {
                    if part.is_empty() {
                        continue;
                    }
                    let n: u32 = part.parse().map_err(|_| {
                        ToolError::new(ErrorCode::DecodeError, "mã ASCII không hợp lệ")
                    })?;
                    out.push(char::from_u32(n).ok_or_else(|| {
                        ToolError::new(ErrorCode::DecodeError, "mã ASCII ngoài phạm vi")
                    })?);
                }
                out
            } else {
                let radix = u64_or(input, "radix", 10);
                text.chars()
                    .map(|c| match radix {
                        16 => format!("{:02X}", c as u32),
                        8 => format!("{:03o}", c as u32),
                        2 => format!("{:08b}", c as u32),
                        _ => (c as u32).to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
        "codepoint" => {
            if decode {
                decode_codepoints(&text)?
            } else {
                text.chars()
                    .map(|c| format!("U+{:04X}", c as u32))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
        "unicode" => {
            if decode {
                decode_unicode_escapes(&text)
            } else {
                let style = str_field(input, &["style"])
                    .unwrap_or("js")
                    .to_ascii_lowercase();
                let mut out = String::new();
                for c in text.chars() {
                    let n = c as u32;
                    if style == "js" && c == '\\' {
                        out.push_str("\\\\");
                    } else if (0x20..=0x7E).contains(&n) {
                        out.push(c);
                    } else {
                        match style.as_str() {
                            "es6" => out.push_str(&format!("\\u{{{n:X}}}")),
                            "python" => {
                                if n <= 0xFFFF {
                                    out.push_str(&format!("\\u{n:04x}"));
                                } else {
                                    out.push_str(&format!("\\U{n:08x}"));
                                }
                            }
                            "css" => out.push_str(&format!("\\{n:x} ")),
                            "html" => out.push_str(&format!("&#x{n:X};")),
                            _ => {
                                if n <= 0xFFFF {
                                    out.push_str(&format!("\\u{n:04X}"));
                                } else {
                                    let v = n - 0x10000;
                                    let hi = 0xD800 + (v >> 10);
                                    let lo = 0xDC00 + (v & 0x3FF);
                                    out.push_str(&format!("\\u{hi:04X}\\u{lo:04X}"));
                                }
                            }
                        }
                    }
                }
                out
            }
        }
        "url" => {
            if decode {
                let plus_space = bool_or(input, "plus_as_space", true);
                let prep = if plus_space {
                    text.replace('+', " ")
                } else {
                    text
                };
                percent_encoding::percent_decode_str(&prep)
                    .decode_utf8_lossy()
                    .into_owned()
            } else if bool_or(input, "full_url", false) {
                const URI_SET: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
                    .remove(b'-')
                    .remove(b'_')
                    .remove(b'.')
                    .remove(b'!')
                    .remove(b'~')
                    .remove(b'*')
                    .remove(b'\'')
                    .remove(b'(')
                    .remove(b')')
                    .remove(b';')
                    .remove(b',')
                    .remove(b'/')
                    .remove(b'?')
                    .remove(b':')
                    .remove(b'@')
                    .remove(b'&')
                    .remove(b'=')
                    .remove(b'+')
                    .remove(b'$')
                    .remove(b'#');
                percent_encoding::utf8_percent_encode(&text, URI_SET).to_string()
            } else {
                const SET: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
                    .remove(b'-')
                    .remove(b'_')
                    .remove(b'.')
                    .remove(b'!')
                    .remove(b'~')
                    .remove(b'*')
                    .remove(b'\'')
                    .remove(b'(')
                    .remove(b')');
                let enc = percent_encoding::utf8_percent_encode(&text, SET).to_string();
                if bool_or(input, "plus_as_space", false) {
                    enc.replace("%20", "+")
                } else {
                    enc
                }
            }
        }
        "html" => {
            if decode {
                html_escape_decode(&text)
            } else if bool_or(input, "encode_non_ascii", false) {
                let mut out = String::with_capacity(text.len());
                for c in text.chars() {
                    match c {
                        '&' => out.push_str("&amp;"),
                        '<' => out.push_str("&lt;"),
                        '>' => out.push_str("&gt;"),
                        '"' => out.push_str("&quot;"),
                        '\'' => out.push_str("&#39;"),
                        c if !c.is_ascii() => out.push_str(&format!("&#{};", c as u32)),
                        c => out.push(c),
                    }
                }
                out
            } else {
                html_escape(&text)
            }
        }
        "rot13" => {
            let mode_s = str_field(input, &["mode", "variant"])
                .unwrap_or("")
                .to_ascii_lowercase();
            let rot = u64_or(input, "rot", 0);
            if mode_s == "rot47" || rot == 47 {
                rot47(&text)
            } else if let Some(shift) = input.get("shift").and_then(Value::as_i64) {
                caesar_shift(&text, if decode { -shift } else { shift })
            } else {
                rot13(&text)
            }
        }
        "morse" => {
            if decode {
                morse_decode(&text)?
            } else {
                morse_encode(&text)
            }
        }
        "regex" => {
            let escaped_lines: Vec<String> = text
                .lines()
                .map(|line| {
                    let mut out = String::with_capacity(line.len() * 2);
                    for c in line.chars() {
                        if matches!(
                            c,
                            '.' | '*'
                                | '+'
                                | '?'
                                | '^'
                                | '$'
                                | '{'
                                | '}'
                                | '('
                                | ')'
                                | '['
                                | ']'
                                | '|'
                                | '\\'
                                | '/'
                        ) {
                            out.push('\\');
                        }
                        out.push(c);
                    }
                    out
                })
                .collect();
            if bool_or(input, "join_or", false) {
                escaped_lines.join("|")
            } else {
                let mut joined = escaped_lines.join("\n");
                if text.ends_with('\n') && !joined.is_empty() {
                    joined.push('\n');
                }
                joined
            }
        }
        _ => {
            return Err(ToolError::new(
                ErrorCode::UnsupportedFormat,
                format!("codec `{op}` chưa hỗ trợ"),
            ))
        }
    };
    Ok(ToolOutput::json(json!({ "result": value })))
}

// 155+ HTML5 named entities decoded in a single pass!
fn lookup_html_entity(name: &str) -> Option<&'static str> {
    Some(match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => "\u{00A0}",
        "iexcl" => "¡",
        "cent" => "¢",
        "pound" => "£",
        "curren" => "¤",
        "yen" => "¥",
        "brvbar" => "¦",
        "sect" => "§",
        "uml" => "¨",
        "copy" => "©",
        "ordf" => "ª",
        "laquo" => "«",
        "not" => "¬",
        "shy" => "\u{00AD}",
        "reg" => "®",
        "macr" => "¯",
        "deg" => "°",
        "plusmn" => "±",
        "sup2" => "²",
        "sup3" => "³",
        "acute" => "´",
        "micro" => "µ",
        "para" => "¶",
        "middot" => "·",
        "cedil" => "¸",
        "sup1" => "¹",
        "ordm" => "º",
        "raquo" => "»",
        "frac14" => "¼",
        "frac12" => "½",
        "frac34" => "¾",
        "iquest" => "¿",
        "Agrave" => "À",
        "Aacute" => "Á",
        "Acirc" => "Â",
        "Atilde" => "Ã",
        "Auml" => "Ä",
        "Aring" => "Å",
        "AElig" => "Æ",
        "Ccedil" => "Ç",
        "Egrave" => "È",
        "Eacute" => "É",
        "Ecirc" => "Ê",
        "Euml" => "Ë",
        "Igrave" => "Ì",
        "Iacute" => "Í",
        "Icirc" => "Î",
        "Iuml" => "Ï",
        "ETH" => "Ð",
        "Ntilde" => "Ñ",
        "Ograve" => "Ò",
        "Oacute" => "Ó",
        "Ocirc" => "Ô",
        "Otilde" => "Õ",
        "Ouml" => "Ö",
        "times" => "×",
        "Oslash" => "Ø",
        "Ugrave" => "Ù",
        "Uacute" => "Ú",
        "Ucirc" => "Û",
        "Uuml" => "Ü",
        "Yacute" => "Ý",
        "THORN" => "Þ",
        "szlig" => "ß",
        "agrave" => "à",
        "aacute" => "á",
        "acirc" => "â",
        "atilde" => "ã",
        "auml" => "ä",
        "aring" => "å",
        "aelig" => "æ",
        "ccedil" => "ç",
        "egrave" => "è",
        "eacute" => "é",
        "ecirc" => "ê",
        "euml" => "ë",
        "igrave" => "ì",
        "iacute" => "í",
        "icirc" => "î",
        "iuml" => "ï",
        "eth" => "ð",
        "ntilde" => "ñ",
        "ograve" => "ò",
        "oacute" => "ó",
        "ocirc" => "ô",
        "otilde" => "õ",
        "ouml" => "ö",
        "divide" => "÷",
        "oslash" => "ø",
        "ugrave" => "ù",
        "uacute" => "ú",
        "ucirc" => "û",
        "uuml" => "ü",
        "yacute" => "ý",
        "thorn" => "þ",
        "yuml" => "ÿ",
        "OElig" => "Œ",
        "oelig" => "œ",
        "Scaron" => "Š",
        "scaron" => "š",
        "Yuml" => "Ÿ",
        "fnof" => "ƒ",
        "circ" => "ˆ",
        "tilde" => "˜",
        "Alpha" => "Α",
        "Beta" => "Β",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Epsilon" => "Ε",
        "Zeta" => "Ζ",
        "Eta" => "Η",
        "Theta" => "Θ",
        "Iota" => "Ι",
        "Kappa" => "Κ",
        "Lambda" => "Λ",
        "Mu" => "Μ",
        "Nu" => "Ν",
        "Xi" => "Ξ",
        "Omicron" => "Ο",
        "Pi" => "Π",
        "Rho" => "Ρ",
        "Sigma" => "Σ",
        "Tau" => "Τ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Chi" => "Χ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "omicron" => "ο",
        "pi" => "π",
        "rho" => "ρ",
        "sigmaf" => "ς",
        "sigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "ensp" => "\u{2002}",
        "emsp" => "\u{2003}",
        "thinsp" => "\u{2009}",
        "zwnj" => "\u{200C}",
        "zwj" => "\u{200D}",
        "lrm" => "\u{200E}",
        "rlm" => "\u{200F}",
        "ndash" => "–",
        "mdash" => "—",
        "lsquo" => "‘",
        "rsquo" => "’",
        "sbquo" => "‚",
        "ldquo" => "“",
        "rdquo" => "”",
        "bdquo" => "„",
        "dagger" => "†",
        "Dagger" => "‡",
        "bull" => "•",
        "hellip" => "…",
        "permil" => "‰",
        "prime" => "′",
        "Prime" => "″",
        "lsaquo" => "‹",
        "rsaquo" => "›",
        "oline" => "‾",
        "frasl" => "⁄",
        "euro" => "€",
        "image" => "ℑ",
        "weierp" => "℘",
        "real" => "ℜ",
        "trade" => "™",
        "alefsym" => "ℵ",
        "larr" => "←",
        "uarr" => "↑",
        "rarr" => "→",
        "darr" => "↓",
        "harr" => "↔",
        "crarr" => "↵",
        "lArr" => "⇐",
        "uArr" => "⇑",
        "rArr" => "⇒",
        "dArr" => "⇓",
        "hArr" => "⇔",
        "forall" => "∀",
        "part" => "∂",
        "exist" => "∃",
        "empty" => "∅",
        "nabla" => "∇",
        "isin" => "∈",
        "notin" => "∉",
        "ni" => "∋",
        "prod" => "∏",
        "sum" => "∑",
        "minus" => "−",
        "lowast" => "∗",
        "radic" => "√",
        "prop" => "∝",
        "infin" => "∞",
        "ang" => "∠",
        "and" => "∧",
        "or" => "∨",
        "cap" => "∩",
        "cup" => "∪",
        "int" => "∫",
        "there4" => "∴",
        "sim" => "∼",
        "cong" => "≅",
        "asymp" => "≈",
        "ne" => "≠",
        "equiv" => "≡",
        "le" => "≤",
        "ge" => "≥",
        "sub" => "⊂",
        "sup" => "⊃",
        "nsub" => "⊄",
        "sube" => "⊆",
        "supe" => "⊇",
        "oplus" => "⊕",
        "otimes" => "⊗",
        "perp" => "⊥",
        "sdot" => "⋅",
        "lceil" => "⌈",
        "rceil" => "⌉",
        "lfloor" => "⌊",
        "rfloor" => "⌋",
        "lang" => "⟨",
        "rang" => "⟩",
        "loz" => "◊",
        "spades" => "♠",
        "clubs" => "♣",
        "hearts" => "♥",
        "diams" => "♦",
        _ => return None,
    })
}

pub(super) fn html_escape_decode(input: &str) -> String {
    RE_HTML_ENTITY
        .replace_all(input, |caps: &regex::Captures| {
            let raw = &caps[1];
            if let Some(dec_or_hex) = raw.strip_prefix('#') {
                let n = if let Some(hex) = dec_or_hex
                    .strip_prefix('x')
                    .or_else(|| dec_or_hex.strip_prefix('X'))
                {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    dec_or_hex.parse().ok()
                };
                return n
                    .filter(|&v| v != 0)
                    .and_then(char::from_u32)
                    .map_or_else(|| caps[0].to_owned(), |c| c.to_string());
            }
            lookup_html_entity(raw).map_or_else(|| caps[0].to_owned(), ToOwned::to_owned)
        })
        .into_owned()
}

fn rot13(input: &str) -> String {
    caesar_shift(input, 13)
}

fn caesar_shift(input: &str, shift: i64) -> String {
    let s = shift.rem_euclid(26) as u8;
    input
        .chars()
        .map(|c| match c {
            'a'..='z' => char::from(b'a' + (c as u8 - b'a' + s) % 26),
            'A'..='Z' => char::from(b'A' + (c as u8 - b'A' + s) % 26),
            _ => c,
        })
        .collect()
}

fn rot47(input: &str) -> String {
    input
        .chars()
        .map(|c| {
            let u = c as u32;
            if (33..=126).contains(&u) {
                char::from_u32(33 + (u - 33 + 47) % 94).unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

fn ascii_fold(input: &str) -> String {
    let mut out = String::new();
    for c in input.nfd() {
        match get_general_category(c) {
            GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark => continue,
            _ => {}
        }
        match c {
            'đ' | 'Đ' => out.push('d'),
            c if c.is_ascii() => out.push(c.to_ascii_lowercase()),
            _ => {}
        }
    }
    out
}

const MORSE_TABLE: &[(&str, &str)] = &[
    ("a", ".-"),
    ("b", "-..."),
    ("c", "-.-."),
    ("d", "-.."),
    ("e", "."),
    ("f", "..-."),
    ("g", "--."),
    ("h", "...."),
    ("i", ".."),
    ("j", ".---"),
    ("k", "-.-"),
    ("l", ".-.."),
    ("m", "--"),
    ("n", "-."),
    ("o", "---"),
    ("p", ".--."),
    ("q", "--.-"),
    ("r", ".-."),
    ("s", "..."),
    ("t", "-"),
    ("u", "..-"),
    ("v", "...-"),
    ("w", ".--"),
    ("x", "-..-"),
    ("y", "-.--"),
    ("z", "--.."),
    ("0", "-----"),
    ("1", ".----"),
    ("2", "..---"),
    ("3", "...--"),
    ("4", "....-"),
    ("5", "....."),
    ("6", "-...."),
    ("7", "--..."),
    ("8", "---.."),
    ("9", "----."),
    (".", ".-.-.-"),
    (",", "--..--"),
    ("?", "..--.."),
    ("'", ".----."),
    ("!", "-.-.--"),
    ("/", "-..-."),
    ("(", "-.--."),
    (")", "-.--.-"),
    ("&", ".-..."),
    (":", "---..."),
    (";", "-.-.-."),
    ("=", "-...-"),
    ("+", ".-.-."),
    ("-", "-....-"),
    ("_", "..--.-"),
    ("\"", ".-..-."),
    ("$", "...-..-"),
    ("@", ".--.-."),
];

fn morse_encode(input: &str) -> String {
    let map: HashMap<char, &str> = MORSE_TABLE
        .iter()
        .map(|(a, b)| (a.chars().next().unwrap_or(' '), *b))
        .collect();
    input
        .split_whitespace()
        .map(|w| {
            ascii_fold(w)
                .chars()
                .filter_map(|c| map.get(&c).copied())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

fn morse_decode(input: &str) -> Result<String> {
    let map: HashMap<&str, &str> = MORSE_TABLE.iter().map(|(a, b)| (*b, *a)).collect();
    let mut out = String::new();
    for (i, w) in input.split('/').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        for code in w.split_whitespace() {
            out.push_str(map.get(code).copied().unwrap_or("?"));
        }
    }
    Ok(out)
}
