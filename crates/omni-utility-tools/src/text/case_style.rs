//! Case conversions, URL slugifier, 22 Unicode font styles, unstyle, upside-down, and smart quotes.

use crate::common::*;
use serde_json::{json, Map, Value};
use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;

pub fn fold_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.nfd() {
        match get_general_category(c) {
            GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark => continue,
            _ => {}
        }
        let c = match c {
            'đ' => 'd',
            'Đ' => 'D',
            _ => c,
        };
        if c.is_alphanumeric() {
            out.push(c);
        } else {
            out.push(' ');
        }
    }
    out
}

fn words_for_case(text: &str) -> Vec<String> {
    let folded = fold_case(text);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in folded.chars() {
        if c.is_alphanumeric() {
            if prev_lower && c.is_uppercase() && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            cur.push(c);
            prev_lower = c.is_lowercase();
        } else {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn case_word(w: &str, index: usize, kind: &str) -> String {
    let lower = w.to_lowercase();
    match kind {
        "camel" | "pascal" | "train" => {
            let mut c = lower.chars();
            let first = c
                .next()
                .map(|x| x.to_uppercase().collect::<String>())
                .unwrap_or_default();
            format!("{first}{}", c.collect::<String>())
        }
        "constant" => w.to_uppercase(),
        "sentence" => {
            if index == 0 {
                let mut c = lower.chars();
                let first = c
                    .next()
                    .map(|x| x.to_uppercase().collect::<String>())
                    .unwrap_or_default();
                format!("{first}{}", c.collect::<String>())
            } else {
                lower
            }
        }
        _ => lower,
    }
}

fn sentence_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cap = true;
    for c in text.chars() {
        if cap && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            cap = false;
        } else {
            out.extend(c.to_lowercase());
        }
        if matches!(c, '.' | '!' | '?' | '\n') {
            cap = true;
        }
    }
    out
}

fn title_token(token: &str) -> String {
    let has_lower = token.chars().any(|c| c.is_lowercase());
    let mut out = String::with_capacity(token.len());
    let mut first = true;
    for c in token.chars() {
        if c.is_alphabetic() {
            if first {
                out.extend(c.to_uppercase());
                first = false;
            } else if has_lower {
                out.extend(c.to_lowercase());
            } else {
                out.push(c);
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn title_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for part in text.split_inclusive(char::is_whitespace) {
        let word = part.trim_end_matches(char::is_whitespace);
        out.push_str(&title_token(word));
        out.push_str(&part[word.len()..]);
    }
    out
}

fn convert_case_line(text: &str, kind: &str) -> String {
    let ws = words_for_case(text);
    match kind {
        "camel" => {
            let mut out = String::new();
            for (i, w) in ws.iter().enumerate() {
                out.push_str(&case_word(w, i, if i == 0 { "lower" } else { "camel" }));
            }
            out
        }
        "pascal" => ws.iter().map(|w| case_word(w, 0, "pascal")).collect(),
        "snake" => ws
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("_"),
        "constant" => ws
            .iter()
            .map(|w| w.to_uppercase())
            .collect::<Vec<_>>()
            .join("_"),
        "kebab" => ws
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("-"),
        "dot" => ws
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("."),
        "path" => ws
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("/"),
        "train" => ws
            .iter()
            .map(|w| case_word(w, 0, "train"))
            .collect::<Vec<_>>()
            .join("-"),
        _ => text.to_owned(),
    }
}

pub(super) fn convert_case(text: &str, kind: &str) -> String {
    match kind {
        "upper" => text.to_uppercase(),
        "lower" => text.to_lowercase(),
        "sentence" => sentence_case(text),
        "title" => title_case(text),
        "toggle" => text
            .chars()
            .map(|c| {
                if c.is_uppercase() {
                    c.to_lowercase().next().unwrap_or(c)
                } else {
                    c.to_uppercase().next().unwrap_or(c)
                }
            })
            .collect(),
        "alternating" => text
            .chars()
            .enumerate()
            .map(|(i, c)| {
                if i % 2 == 0 {
                    c.to_lowercase().next().unwrap_or(c)
                } else {
                    c.to_uppercase().next().unwrap_or(c)
                }
            })
            .collect(),
        _ => text
            .split('\n')
            .map(|line| convert_case_line(line, kind))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn slugify_line(text: &str, sep: &str) -> String {
    let folded = fold_case(text);
    let mut out = String::new();
    for w in folded.split_whitespace() {
        if !out.is_empty() {
            out.push_str(sep);
        }
        out.push_str(&w.to_lowercase());
    }
    out
}

pub fn slugify(text: &str, sep: &str) -> String {
    text.split('\n')
        .map(|line| slugify_line(line, sep))
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------------
// 22 Unicode fancy font styles + reversible unstyle + upside-down
// ---------------------------------------------------------------------------

fn math_block_char(upper_base: u32, lower_base: u32, c: char) -> Option<char> {
    if c.is_ascii_uppercase() {
        char::from_u32(upper_base + (c as u32 - 'A' as u32))
    } else if c.is_ascii_lowercase() {
        char::from_u32(lower_base + (c as u32 - 'a' as u32))
    } else {
        None
    }
}

fn styled_char(style: &str, c: char) -> Option<char> {
    match style {
        "bold" => math_block_char(0x1D400, 0x1D41A, c).or_else(|| {
            if c.is_ascii_digit() {
                char::from_u32(0x1D7CE + (c as u32 - '0' as u32))
            } else {
                None
            }
        }),
        "bold_sans" => math_block_char(0x1D5D4, 0x1D5EE, c).or_else(|| {
            if c.is_ascii_digit() {
                char::from_u32(0x1D7EC + (c as u32 - '0' as u32))
            } else {
                None
            }
        }),
        "sans" => math_block_char(0x1D5A0, 0x1D5BA, c).or_else(|| {
            if c.is_ascii_digit() {
                char::from_u32(0x1D7E2 + (c as u32 - '0' as u32))
            } else {
                None
            }
        }),
        "italic" => {
            if c == 'h' {
                Some('\u{210E}')
            } else {
                math_block_char(0x1D434, 0x1D44E, c)
            }
        }
        "italic_sans" => math_block_char(0x1D608, 0x1D622, c),
        "bold_italic" => math_block_char(0x1D468, 0x1D482, c),
        "bold_italic_sans" => math_block_char(0x1D63C, 0x1D656, c),
        "script" => match c {
            'B' => Some('\u{212C}'),
            'E' => Some('\u{2130}'),
            'F' => Some('\u{2131}'),
            'H' => Some('\u{210B}'),
            'I' => Some('\u{2110}'),
            'L' => Some('\u{2112}'),
            'M' => Some('\u{2133}'),
            'R' => Some('\u{211B}'),
            'e' => Some('\u{212F}'),
            'g' => Some('\u{210A}'),
            'o' => Some('\u{2134}'),
            _ => math_block_char(0x1D49C, 0x1D4B6, c),
        },
        "bold_script" => math_block_char(0x1D4D0, 0x1D4EA, c),
        "fraktur" => match c {
            'C' => Some('\u{212D}'),
            'H' => Some('\u{210C}'),
            'I' => Some('\u{2111}'),
            'R' => Some('\u{211C}'),
            'Z' => Some('\u{2128}'),
            _ => math_block_char(0x1D504, 0x1D51E, c),
        },
        "bold_fraktur" => math_block_char(0x1D56C, 0x1D586, c),
        "mono" => math_block_char(0x1D670, 0x1D68A, c).or_else(|| {
            if c.is_ascii_digit() {
                char::from_u32(0x1D7F6 + (c as u32 - '0' as u32))
            } else {
                None
            }
        }),
        "double" => match c {
            'C' => Some('\u{2102}'),
            'H' => Some('\u{210D}'),
            'N' => Some('\u{2115}'),
            'P' => Some('\u{2119}'),
            'Q' => Some('\u{211A}'),
            'R' => Some('\u{211D}'),
            'Z' => Some('\u{2124}'),
            _ => math_block_char(0x1D538, 0x1D552, c).or_else(|| {
                if c.is_ascii_digit() {
                    char::from_u32(0x1D7D8 + (c as u32 - '0' as u32))
                } else {
                    None
                }
            }),
        },
        "smallcaps" => {
            let s = match c.to_ascii_lowercase() {
                'a' => "ᴀ",
                'b' => "ʙ",
                'c' => "ᴄ",
                'd' => "ᴅ",
                'e' => "ᴇ",
                'f' => "ꜰ",
                'g' => "ɢ",
                'h' => "ʜ",
                'i' => "ɪ",
                'j' => "ᴊ",
                'k' => "ᴋ",
                'l' => "ʟ",
                'm' => "ᴍ",
                'n' => "ɴ",
                'o' => "ᴏ",
                'p' => "ᴘ",
                'q' => "ǫ",
                'r' => "ʀ",
                's' => "ꜱ",
                't' => "ᴛ",
                'u' => "ᴜ",
                'v' => "ᴠ",
                'w' => "ᴡ",
                'x' => "x",
                'y' => "ʏ",
                'z' => "ᴢ",
                _ => "",
            };
            s.chars().next().or_else(|| c.to_lowercase().next())
        }
        "fullwidth" => {
            if c == ' ' {
                Some('\u{3000}')
            } else if c.is_ascii_graphic() {
                char::from_u32(0xFF01 + (c as u32 - 0x21)).or(Some(c))
            } else {
                None
            }
        }
        "circled" => {
            if c.is_ascii_uppercase() {
                char::from_u32(0x24B6 + (c as u32 - 'A' as u32))
            } else if c.is_ascii_lowercase() {
                char::from_u32(0x24D0 + (c as u32 - 'a' as u32))
            } else {
                None
            }
        }
        "circled_digits" => {
            if c.is_ascii_uppercase() {
                char::from_u32(0x24B6 + (c as u32 - 'A' as u32))
            } else if c.is_ascii_lowercase() {
                char::from_u32(0x24D0 + (c as u32 - 'a' as u32))
            } else if c == '0' {
                Some('\u{24EA}')
            } else if ('1'..='9').contains(&c) {
                char::from_u32(0x2460 + (c as u32 - '1' as u32))
            } else {
                None
            }
        }
        "circled_black" => {
            let up = c.to_ascii_uppercase();
            if up.is_ascii_uppercase() {
                char::from_u32(0x1F150 + (up as u32 - 'A' as u32))
            } else if c == '0' {
                Some('\u{24FF}')
            } else if ('1'..='9').contains(&c) {
                char::from_u32(0x2776 + (c as u32 - '1' as u32))
            } else {
                None
            }
        }
        "squared" => {
            let up = c.to_ascii_uppercase();
            if up.is_ascii_uppercase() {
                char::from_u32(0x1F130 + (up as u32 - 'A' as u32))
            } else {
                None
            }
        }
        "squared_black" => {
            let up = c.to_ascii_uppercase();
            if up.is_ascii_uppercase() {
                char::from_u32(0x1F170 + (up as u32 - 'A' as u32))
            } else {
                None
            }
        }
        "parenthesized" => {
            let lo = c.to_ascii_lowercase();
            if lo.is_ascii_lowercase() {
                char::from_u32(0x249C + (lo as u32 - 'a' as u32))
            } else if ('1'..='9').contains(&c) {
                char::from_u32(0x2474 + (c as u32 - '1' as u32))
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(super) fn styled(style: &str, text: &str) -> String {
    let combining_mark = match style {
        "strike" => Some('\u{0336}'),
        "slash" => Some('\u{0338}'),
        "underline" => Some('\u{0332}'),
        "overline" => Some('\u{0305}'),
        _ => None,
    };
    if let Some(mark) = combining_mark {
        let mut out = String::with_capacity(text.len() * 2);
        for c in text.chars() {
            out.push(c);
            if c != '\n' {
                out.push(mark);
            }
        }
        return out;
    }
    if style == "upside" || style == "upside_down" {
        return upside_down(text);
    }
    let mut out = String::with_capacity(text.len() * 2);
    for c in text.chars() {
        if c == '\n' {
            out.push(c);
            continue;
        }
        let cs = c.to_string();
        let mut chars = cs.nfd();
        let base = chars.next().unwrap_or(c);
        match styled_char(style, base) {
            Some(m) => out.push(m),
            None => out.push(base),
        }
        out.extend(chars);
    }
    out
}

const FANCY_STYLES: &[&str] = &[
    "bold",
    "bold_sans",
    "sans",
    "italic",
    "italic_sans",
    "bold_italic",
    "bold_italic_sans",
    "script",
    "bold_script",
    "fraktur",
    "bold_fraktur",
    "double",
    "mono",
    "smallcaps",
    "fullwidth",
    "circled",
    "circled_black",
    "squared",
    "squared_black",
    "parenthesized",
    "strike",
    "slash",
    "underline",
    "overline",
    "upside",
];

pub(super) fn fancy_text_tool(slug: &str, input: &Value, t: &str) -> Value {
    let default_style = match slug {
        "upside-down-text" => "upside",
        "bold-unicode-text" => str_field(input, &["variant", "style"]).unwrap_or("bold"),
        "italic-unicode-text" => str_field(input, &["variant", "style"]).unwrap_or("italic"),
        "script-unicode-text" => str_field(input, &["variant", "style"]).unwrap_or("script"),
        "bubble-unicode-text" => match str_field(input, &["variant", "style"]).unwrap_or("white") {
            "black" => "circled_black",
            "squared" => "squared",
            "squared_black" => "squared_black",
            _ => "circled",
        },
        "small-caps-text" => "smallcaps",
        "strikethrough-text" => match str_field(input, &["variant", "style"]).unwrap_or("strike") {
            "slash" => "slash",
            "underline" => "underline",
            "overline" => "overline",
            _ => "strike",
        },
        _ => str_field(input, &["style", "mode", "op", "kind"]).unwrap_or("bold"),
    };
    let primary = styled(default_style, t);
    if slug == "fancy-text-generator" {
        let mut styles = Map::new();
        for &s in FANCY_STYLES {
            styles.insert(s.to_owned(), Value::String(styled(s, t)));
        }
        json!({"text": primary, "style": default_style, "styles": styles, "count": FANCY_STYLES.len()})
    } else {
        json!({"text": primary})
    }
}

fn upside_char(c: char) -> Option<&'static str> {
    Some(match c {
        'a' => "ɐ",
        'b' => "q",
        'c' => "ɔ",
        'd' => "p",
        'e' => "ǝ",
        'f' => "ɟ",
        'g' => "ƃ",
        'h' => "ɥ",
        'i' => "ᴉ",
        'j' => "ɾ",
        'k' => "ʞ",
        'l' => "l",
        'm' => "ɯ",
        'n' => "u",
        'o' => "o",
        'p' => "d",
        'q' => "b",
        'r' => "ɹ",
        's' => "s",
        't' => "ʇ",
        'u' => "n",
        'v' => "ʌ",
        'w' => "ʍ",
        'x' => "x",
        'y' => "ʎ",
        'z' => "z",
        'A' => "∀",
        'B' => "ᗺ",
        'C' => "Ɔ",
        'D' => "ᗡ",
        'E' => "Ǝ",
        'F' => "Ⅎ",
        'G' => "⅁",
        'H' => "H",
        'I' => "I",
        'J' => "ſ",
        'K' => "ʞ",
        'L' => "˥",
        'M' => "W",
        'N' => "N",
        'O' => "O",
        'P' => "Ԁ",
        'Q' => "Ό",
        'R' => "ᴚ",
        'S' => "S",
        'T' => "⊥",
        'U' => "∩",
        'V' => "Λ",
        'W' => "M",
        'X' => "X",
        'Y' => "⅄",
        'Z' => "Z",
        '0' => "0",
        '1' => "Ɩ",
        '2' => "ᄅ",
        '3' => "Ɛ",
        '4' => "ㄣ",
        '5' => "ϛ",
        '6' => "9",
        '7' => "ㄥ",
        '8' => "8",
        '9' => "6",
        '.' => "˙",
        ',' => "'",
        '?' => "¿",
        '!' => "¡",
        '\'' => ",",
        '"' => "„",
        '(' => ")",
        ')' => "(",
        '[' => "]",
        ']' => "[",
        '{' => "}",
        '}' => "{",
        '<' => ">",
        '>' => "<",
        '_' => "‾",
        '&' => "⅋",
        _ => return None,
    })
}

fn upside_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len() * 2);
    for c in line.chars().rev() {
        if c.is_ascii() {
            if let Some(m) = upside_char(c) {
                out.push_str(m);
            } else {
                out.push(c);
            }
            continue;
        }
        let cs = c.to_string();
        let mut chars = cs.nfd();
        let base = chars.next().unwrap_or(c);
        let marks: String = chars.collect();
        if matches!(
            base,
            'a' | 'e' | 'i' | 'u' | 'y' | 'A' | 'E' | 'I' | 'U' | 'Y'
        ) {
            if let Some(m) = upside_char(base) {
                out.push_str(m);
                out.push_str(&marks);
                continue;
            }
        }
        out.push(c);
    }
    out
}

pub(super) fn upside_down(text: &str) -> String {
    text.split('\n')
        .map(upside_line)
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn unstyle(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\u{0336}' | '\u{0338}' | '\u{0332}' | '\u{0305}') {
            continue;
        }
        let n = c as u32;
        let plain = match n {
            0x1D400..=0x1D6A3 => {
                let idx = (n - 0x1D400) % 52;
                let base = if idx < 26 {
                    b'A' as u32
                } else {
                    (b'a' as u32) - 26
                };
                char::from_u32(base + idx)
            }
            0x1D7CE..=0x1D7FF => {
                let idx = (n - 0x1D7CE) % 10;
                char::from_u32((b'0' as u32) + idx)
            }
            0x210E => Some('h'),
            0x212C => Some('B'),
            0x2130 => Some('E'),
            0x2131 => Some('F'),
            0x210B => Some('H'),
            0x2110 => Some('I'),
            0x2112 => Some('L'),
            0x2133 => Some('M'),
            0x211B => Some('R'),
            0x212F => Some('e'),
            0x210A => Some('g'),
            0x2134 => Some('o'),
            0x2102 => Some('C'),
            0x210D => Some('H'),
            0x2115 => Some('N'),
            0x2119 => Some('P'),
            0x211A => Some('Q'),
            0x211D => Some('R'),
            0x2124 => Some('Z'),
            0x212D => Some('C'),
            0x210C => Some('H'),
            0x2111 => Some('I'),
            0x211C => Some('R'),
            0x2128 => Some('Z'),
            0x24B6..=0x24CF => char::from_u32((n - 0x24B6) + 'A' as u32),
            0x24D0..=0x24E9 => char::from_u32((n - 0x24D0) + 'a' as u32),
            0x2460..=0x2468 => char::from_u32((n - 0x2460) + '1' as u32),
            0x24EA | 0x24FF => Some('0'),
            0x2776..=0x277E => char::from_u32((n - 0x2776) + '1' as u32),
            0x249C..=0x24B5 => char::from_u32((n - 0x249C) + 'a' as u32),
            0x2474..=0x247C => char::from_u32((n - 0x2474) + '1' as u32),
            0x1F130..=0x1F149 => char::from_u32((n - 0x1F130) + 'A' as u32),
            0x1F150..=0x1F169 => char::from_u32((n - 0x1F150) + 'A' as u32),
            0x1F170..=0x1F189 => char::from_u32((n - 0x1F170) + 'A' as u32),
            0x3000 => Some(' '),
            0xFF01..=0xFF5E => char::from_u32((n - 0xFF01) + 0x21),
            _ => match c {
                'ᴀ' => Some('a'),
                'ʙ' => Some('b'),
                'ᴄ' => Some('c'),
                'ᴅ' => Some('d'),
                'ᴇ' => Some('e'),
                'ꜰ' => Some('f'),
                'ɢ' => Some('g'),
                'ʜ' => Some('h'),
                'ɪ' => Some('i'),
                'ᴊ' => Some('j'),
                'ᴋ' => Some('k'),
                'ʟ' => Some('l'),
                'ᴍ' => Some('m'),
                'ɴ' => Some('n'),
                'ᴏ' => Some('o'),
                'ᴘ' => Some('p'),
                'ǫ' => Some('q'),
                'ʀ' => Some('r'),
                'ꜱ' => Some('s'),
                'ᴛ' => Some('t'),
                'ᴜ' => Some('u'),
                'ᴠ' => Some('v'),
                'ᴡ' => Some('w'),
                'ʏ' => Some('y'),
                'ᴢ' => Some('z'),
                _ => None,
            },
        };
        out.push(plain.unwrap_or(c));
    }
    out.nfc().collect()
}

pub(super) fn smart_quotes_opts(text: &str, style: &str, reverse: bool) -> String {
    if reverse {
        return text
            .replace(['“', '”', '«', '»', '„'], "\"")
            .replace(['‘', '’', '‹', '›'], "'");
    }
    let (od, cd, os, cs) = match style {
        "french" | "guillemet" => ('«', '»', '‹', '›'),
        "german" => ('„', '“', '‚', '‘'),
        _ => ('“', '”', '‘', '’'),
    };
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut open_double = true;
    let mut open_single = true;
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '"' => {
                out.push(if open_double { od } else { cd });
                open_double = !open_double;
            }
            '\'' => {
                let prev_alnum = i > 0 && chars[i - 1].is_alphanumeric();
                let next_alnum = chars.get(i + 1).is_some_and(|n| n.is_alphanumeric());
                if prev_alnum && next_alnum {
                    // Apostrophe in contraction like don't -> right single quote ’
                    out.push('’');
                } else {
                    out.push(if open_single { os } else { cs });
                    open_single = !open_single;
                }
            }
            _ => out.push(c),
        }
    }
    out
}
