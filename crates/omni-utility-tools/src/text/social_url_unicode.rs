//! Unicode inspector, whitespace visualizer, 60+ tracker link cleaner, UTM builder,
//! Lorem Ipsum (Latin + Vietnamese), caption formatter, Vietnamese hashtags, Instagram U+2800 line breaks, thread splitter.

use crate::common::*;
use omni_utility_core::{Result, ToolError};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use unicode_general_category::get_general_category;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

static RE_CAP_BOLD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\*\*([^*\n]+)\*\*").expect("regex"));
static RE_CAP_ITALIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|[^\w*])_([^_\n]+)_").expect("regex"));

const LOREM_VI_SENTENCES: &[&str] = &[
    "Ánh sáng ban mai nhẹ nhàng tràn qua khung cửa sổ mở rộng.",
    "Thành phố thức dậy sau một giấc ngủ dài với nhịp sống hối hả.",
    "Những con phố nhỏ vẫn còn đọng lại hơi sương mỏng đầu ngày.",
    "Mọi người bắt đầu một ngày mới bằng tách cà phê thơm lừng.",
    "Công việc thường ngày đôi khi cũng mang lại nhiều niềm vui giản dị.",
    "Vài trang sách hay giúp tâm trí lắng lại giữa bộn bề lo toan.",
    "Âm thanh quen thuộc của cuộc sống dần trở nên rõ ràng hơn.",
    "Nhịp điệu năng động của đô thị hòa quyện cùng nét bình yên vốn có.",
    "Những điều nhỏ bé nhưng chân thành luôn xứng đáng được trân trọng.",
    "Hãy dành chút thời gian lắng nghe bản thân và tận hưởng hiện tại.",
    "Mỗi hành trình dài đều khởi đầu từ một bước chân vững chắc hôm nay.",
    "Sự kiên nhẫn và tỉ mỉ tạo nên giá trị bền vững theo năm tháng.",
];

const LOREM_LATIN_SENTENCES: &[&str] = &[
    "Lorem ipsum dolor sit amet, consectetur adipiscing elit.",
    "Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.",
    "Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat.",
    "Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur.",
    "Excepteur sint occaecat cupidatat non proident, sunt in culpa qui officia deserunt mollit anim id est laborum.",
    "Curabitur pretium tincidunt lacus, nulla gravida orci a odio.",
    "Nullam varius, turpis et commodo pharetra, est eros bibendum elit, nec luctus magna felis sollicitudin mauris.",
    "Integer in mauris eu nibh euismod gravida, duis ac tellus et risus vulputate vehicula.",
    "Donec lobortis risus a elit, etiam tempor ultrices dui nec sagittis.",
    "Pellentesque habitant morbi tristique senectus et netus et malesuada fames ac turpis egestas.",
];

fn confusable_latin(c: char) -> Option<char> {
    Some(match c {
        'а' => 'a',
        'е' => 'e',
        'ё' => 'e',
        'о' => 'o',
        'р' => 'p',
        'с' => 'c',
        'у' => 'y',
        'х' => 'x',
        'і' => 'i',
        'ј' => 'j',
        'А' => 'A',
        'В' => 'B',
        'Е' => 'E',
        'К' => 'K',
        'М' => 'M',
        'Н' => 'H',
        'О' => 'O',
        'Р' => 'P',
        'С' => 'C',
        'Т' => 'T',
        'Х' => 'X',
        'Α' => 'A',
        'Β' => 'B',
        'Ε' => 'E',
        'Ζ' => 'Z',
        'Η' => 'H',
        'Ι' => 'I',
        'Κ' => 'K',
        'Μ' => 'M',
        'Ν' => 'N',
        'Ο' => 'O',
        'Ρ' => 'P',
        'Τ' => 'T',
        'Χ' => 'X',
        'Υ' => 'Y',
        _ => return None,
    })
}

fn is_invisible_char(c: char) -> bool {
    matches!(
        c,
        '\u{00A0}' | '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{2800}'
    )
}

pub(super) fn inspect_unicode(t: &str) -> Value {
    let mut invisible_count = 0usize;
    let mut confusable_count = 0usize;
    let chars: Vec<_> = t
        .chars()
        .map(|c| {
            let name = unicode_names2::name(c).map_or_else(|| "?".to_owned(), |n| n.to_string());
            let mut u16_buf = [0u16; 2];
            let utf16: Vec<String> = c
                .encode_utf16(&mut u16_buf)
                .iter()
                .map(|u| format!("0x{u:04X}"))
                .collect();
            let inv = is_invisible_char(c);
            if inv {
                invisible_count += 1;
            }
            let conf = confusable_latin(c);
            if conf.is_some() {
                confusable_count += 1;
            }
            let cat = get_general_category(c);
            let is_comb = matches!(
                cat,
                unicode_general_category::GeneralCategory::NonspacingMark
                    | unicode_general_category::GeneralCategory::SpacingMark
                    | unicode_general_category::GeneralCategory::EnclosingMark
            );
            json!({
                "char": c.to_string(),
                "codepoint": format!("U+{:04X}", c as u32),
                "name": name,
                "category": format!("{cat:?}"),
                "utf8_bytes": c.len_utf8(),
                "utf16_units": utf16,
                "html_entity": format!("&#{};", c as u32),
                "css_escape": format!("\\{:X}", c as u32),
                "is_invisible": inv,
                "is_combining": is_comb,
                "confusable_latin": conf.map(|x| x.to_string())
            })
        })
        .collect();
    let nfc_s: String = t.nfc().collect();
    let nfd_s: String = t.nfd().collect();
    let nfkc_s: String = t.nfkc().collect();
    json!({
        "characters": chars,
        "count": t.chars().count(),
        "graphemes": t.graphemes(true).count(),
        "bytes": t.len(),
        "is_nfc": t == nfc_s,
        "nfc": nfc_s,
        "nfd": nfd_s,
        "nfkc": nfkc_s,
        "invisible_count": invisible_count,
        "confusable_count": confusable_count
    })
}

pub(super) fn show_whitespace(t: &str) -> Value {
    let mut visible = String::with_capacity(t.len() * 2);
    let mut cleaned = String::with_capacity(t.len());
    let mut counts: Map<String, Value> = Map::new();
    let mut bump = |k: &str| {
        let cur = counts.get(k).and_then(Value::as_u64).unwrap_or(0);
        counts.insert(k.to_owned(), json!(cur + 1));
    };

    for c in t.chars() {
        match c {
            ' ' => {
                visible.push('·');
                cleaned.push(' ');
                bump("spaces");
            }
            '\t' => {
                visible.push('→');
                cleaned.push('\t');
                bump("tabs");
            }
            '\n' => {
                visible.push_str("¶\n");
                cleaned.push('\n');
                bump("newlines");
            }
            '\r' => {
                visible.push('␍');
                bump("carriage_returns");
            }
            '\u{00a0}' => {
                visible.push('⍽');
                cleaned.push(' ');
                bump("nbsp");
            }
            '\u{3000}' => {
                visible.push('□');
                cleaned.push(' ');
                bump("ideographic_spaces");
            }
            '\u{200b}' => {
                visible.push_str("[ZWSP]");
                bump("zwsp");
            }
            '\u{200c}' => {
                visible.push_str("[ZWNJ]");
                bump("zwnj");
            }
            '\u{200d}' => {
                visible.push_str("[ZWJ]");
                bump("zwj");
            }
            '\u{feff}' => {
                visible.push_str("[BOM]");
                bump("bom");
            }
            '\u{00ad}' => {
                visible.push_str("[SHY]");
                bump("soft_hyphens");
            }
            '\u{2800}' => {
                visible.push_str("[BRAILLE_BLANK]");
                cleaned.push('\u{2800}');
                bump("braille_blanks");
            }
            other => {
                visible.push(other);
                cleaned.push(other);
            }
        }
    }
    json!({"text": visible, "cleaned": cleaned, "counts": counts})
}

const CLEANER_TRACKERS: &[&str] = &[
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "ttclid",
    "twclid",
    "li_fat_id",
    "yclid",
    "ymclid",
    "_ga",
    "_gl",
    "_gac",
    "_ke",
    "mc_cid",
    "mc_eid",
    "igshid",
    "igsh",
    "si",
    "pp",
    "feature",
    "app",
    "ref",
    "ref_src",
    "ref_url",
    "referrer",
    "s",
    "mkt_tok",
    "oly_anon_id",
    "oly_enc_id",
    "vero_id",
    "wickedid",
    "hsctatracking",
    "_hsenc",
    "_hsmi",
    "spm",
    "scm",
    "pvid",
    "algo_pvid",
    "algo_exp_id",
    "zarsrc",
    "at_medium",
    "at_campaign",
    "epik",
    "ncid",
    "srsltid",
    "icid",
    "zanpid",
    "wt_mc",
    "pk_campaign",
    "pk_kwd",
    "sp_atk",
    "sp_csd",
    "xptdk",
    "laz_trackid",
    "_r",
    "_t",
    "is_from_webapp",
    "sender_device",
    "share_id",
    "share_token",
    "u_code",
    "timestamp",
    "sec_uid",
    "tt_from",
    "from_page",
];

fn is_subhost(host: &str, domain: &str) -> bool {
    host == domain
        || host
            .strip_suffix(domain)
            .is_some_and(|prefix| prefix.ends_with('.'))
}

fn unwrap_redirect(u: url::Url) -> url::Url {
    let host = u.host_str().unwrap_or("").to_ascii_lowercase();
    let path = u.path();
    let target_param = if host.contains("google.") && path == "/url" {
        Some(&["q", "url"][..])
    } else if is_subhost(&host, "youtube.com") && path == "/redirect" {
        Some(&["q"][..])
    } else if host == "out.reddit.com" {
        Some(&["url"][..])
    } else if (is_subhost(&host, "facebook.com") && path == "/l.php")
        || (is_subhost(&host, "instagram.com") && (path == "/" || path == "/l/"))
        || host == "l.messenger.com"
        || (is_subhost(&host, "threads.net") && path == "/l")
    {
        Some(&["u"][..])
    } else {
        None
    };
    if let Some(keys) = target_param {
        for (k, v) in u.query_pairs() {
            if keys.contains(&k.as_ref()) {
                if let Ok(inner) = url::Url::parse(&v) {
                    return inner;
                }
            }
        }
    }
    u
}

fn clean_single_url(raw: &str, unwrap: bool) -> Result<(String, Vec<String>)> {
    let mut u = url::Url::parse(raw.trim())
        .map_err(|e| ToolError::field("url", format!("URL không hợp lệ: {e}")))?;
    if unwrap {
        u = unwrap_redirect(u);
    }
    let mut removed = Vec::new();
    let kept: Vec<(String, String)> = u
        .query_pairs()
        .filter(|(k, _)| {
            let kl = k.to_ascii_lowercase();
            let is_tr = kl.starts_with("utm_")
                || kl.starts_with("mtm_")
                || kl.starts_with("hsa_")
                || CLEANER_TRACKERS.contains(&kl.as_str());
            if is_tr {
                removed.push(k.as_ref().to_owned());
                false
            } else {
                true
            }
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    u.set_query(None);
    if !kept.is_empty() {
        let mut q = u.query_pairs_mut();
        for (k, v) in kept {
            q.append_pair(&k, &v);
        }
    }
    Ok((u.to_string(), removed))
}

pub(super) fn clean_link(input: &Value) -> Result<Value> {
    let unwrap = bool_or(input, "unwrap", true);
    if let Some(arr) = input.get("urls").and_then(Value::as_array) {
        let mut urls = Vec::new();
        for item in arr.iter().filter_map(Value::as_str) {
            urls.push(clean_single_url(item, unwrap)?.0);
        }
        return Ok(json!({"urls": urls, "count": urls.len()}));
    }
    let raw =
        str_field(input, &["url", "text"]).ok_or_else(|| ToolError::field("url", "thiếu URL"))?;
    let (cleaned, removed) = clean_single_url(raw, unwrap)?;
    Ok(json!({"url": cleaned, "removed": removed, "removed_count": removed.len()}))
}

pub(super) fn build_utm_link(input: &Value) -> Result<Value> {
    let raw = str_field(input, &["url"]).ok_or_else(|| ToolError::field("url", "thiếu URL"))?;
    let mut u = url::Url::parse(raw.trim())
        .map_err(|e| ToolError::field("url", format!("URL không hợp lệ: {e}")))?;
    let lowercase = bool_or(input, "lowercase", false);
    let slug_vals = bool_or(input, "slugify", false);

    let utm_keys = [
        ("source", "utm_source"),
        ("medium", "utm_medium"),
        ("campaign", "utm_campaign"),
        ("term", "utm_term"),
        ("content", "utm_content"),
    ];
    let mut updates = Map::new();
    for (k, key) in utm_keys {
        if let Some(v) = str_field(input, &[k, key]) {
            if !v.is_empty() {
                let val = if slug_vals {
                    super::case_style::slugify(v, "_")
                } else if lowercase {
                    v.to_lowercase()
                } else {
                    v.to_owned()
                };
                updates.insert(key.to_owned(), Value::String(val));
            }
        }
    }
    let existing: Vec<(String, String)> = u
        .query_pairs()
        .filter(|(k, _)| !updates.contains_key(k.as_ref()))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    u.set_query(None);
    {
        let mut q = u.query_pairs_mut();
        for (k, v) in existing {
            q.append_pair(&k, &v);
        }
        for (k, v) in &updates {
            if let Some(s) = v.as_str() {
                q.append_pair(k, s);
            }
        }
    }
    Ok(json!({"url": u.to_string(), "utm": updates}))
}

pub(super) fn lorem_tool(input: &Value) -> Value {
    let lang = str_field(input, &["lang", "language"])
        .unwrap_or("vi")
        .to_ascii_lowercase();
    let mode = str_field(input, &["mode", "unit"])
        .unwrap_or("paragraphs")
        .to_ascii_lowercase();
    let count = u64_or(
        input,
        if mode == "words" {
            "words"
        } else if mode == "sentences" {
            "sentences"
        } else {
            "paragraphs"
        },
        if mode == "words" {
            50
        } else if mode == "sentences" {
            5
        } else {
            3
        },
    )
    .clamp(1, 500) as usize;
    let seed = u64_or(input, "seed", 7) as usize;
    let as_html = bool_or(input, "html", false);
    let bank: Vec<&str> = match lang.as_str() {
        "latin" | "en" => LOREM_LATIN_SENTENCES.to_vec(),
        "mixed" => LOREM_VI_SENTENCES
            .iter()
            .zip(LOREM_LATIN_SENTENCES.iter())
            .flat_map(|(a, b)| [*a, *b])
            .collect(),
        _ => LOREM_VI_SENTENCES.to_vec(),
    };

    let text = match mode.as_str() {
        "words" => {
            let mut words = Vec::with_capacity(count);
            let mut idx = seed;
            while words.len() < count {
                let sent = bank[idx % bank.len()];
                for w in sent.split_whitespace() {
                    if words.len() >= count {
                        break;
                    }
                    words.push(w.trim_end_matches(['.', ',']));
                }
                idx += 1;
            }
            format!("{}.", words.join(" "))
        }
        "sentences" => (0..count)
            .map(|i| bank[(seed + i * 3) % bank.len()])
            .collect::<Vec<_>>()
            .join(" "),
        _ => {
            let paras: Vec<String> = (0..count)
                .map(|p| {
                    let s1 = bank[(seed + p * 3) % bank.len()];
                    let s2 = bank[(seed + p * 7 + 1) % bank.len()];
                    let s3 = bank[(seed + p * 5 + 2) % bank.len()];
                    if as_html {
                        format!("<p>{s1} {s2} {s3}</p>")
                    } else {
                        format!("{s1} {s2} {s3}")
                    }
                })
                .collect();
            paras.join("\n\n")
        }
    };
    json!({"text": text, "lang": lang, "mode": mode, "count": count})
}

pub(super) fn social_tool(slug: &str, input: &Value, t: &str) -> Value {
    match slug {
        "giu-xuong-dong-instagram" => {
            // Preserve blank lines on Instagram using Braille Pattern Blank U+2800!
            let normalized = t.replace("\r\n", "\n");
            let mut out_lines = Vec::new();
            for line in normalized.split('\n') {
                if line.trim().is_empty() {
                    out_lines.push("\u{2800}".to_owned());
                } else {
                    out_lines.push(line.trim_end().to_owned());
                }
            }
            let out = out_lines.join("\n");
            json!({"text": out, "spacer": "\u{2800}"})
        }
        "dinh-dang-caption" => {
            let limit = u64_or(input, "limit", 2200) as usize;
            let apply_styles = bool_or(input, "format_markdown", true);
            let normalized = t.replace("\r\n", "\n");
            let mut cleaned_lines = Vec::new();
            let mut blank_run = 0usize;
            for line in normalized.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    blank_run += 1;
                    if blank_run <= 1 && !cleaned_lines.is_empty() {
                        cleaned_lines.push(String::new());
                    }
                } else {
                    blank_run = 0;
                    let collapsed = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
                    let styled_line = if apply_styles {
                        let b = RE_CAP_BOLD.replace_all(&collapsed, |c: &regex::Captures| {
                            super::case_style::styled("bold", &c[1])
                        });
                        RE_CAP_ITALIC
                            .replace_all(&b, |c: &regex::Captures| {
                                format!("{}{}", &c[1], super::case_style::styled("italic", &c[2]))
                            })
                            .into_owned()
                    } else {
                        collapsed
                    };
                    cleaned_lines.push(styled_line);
                }
            }
            let full = cleaned_lines.join("\n").trim_end().to_owned();
            let count_total = full.graphemes(true).count();
            let truncated: String = full.graphemes(true).take(limit).collect();
            let ig_safe = truncated
                .split('\n')
                .map(|l| if l.is_empty() { "\u{2800}" } else { l })
                .collect::<Vec<_>>()
                .join("\n");
            json!({
                "text": truncated,
                "instagram_ready": ig_safe,
                "count": truncated.graphemes(true).count(),
                "limit": limit,
                "truncated": count_total > limit
            })
        }
        "tao-hashtag" => {
            let n = u64_or(input, "count", 15).clamp(1, 50) as usize;
            let case_mode = str_field(input, &["case"])
                .unwrap_or("camel")
                .to_ascii_lowercase();
            let mut tags = Vec::new();
            let mut seen = BTreeSet::new();

            // First extract multi-word phrases separated by commas, semicolons, or newlines!
            for phrase in t.split([',', ';', '\n']) {
                let words: Vec<String> = phrase
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| !w.is_empty())
                    .map(|w| super::case_style::fold_case(w).trim().to_owned())
                    .filter(|w| !w.is_empty())
                    .collect();
                if words.is_empty() {
                    continue;
                }
                let joined = match case_mode.as_str() {
                    "lower" | "lowercase" => words
                        .iter()
                        .map(|w| w.to_lowercase())
                        .collect::<Vec<_>>()
                        .join(""),
                    _ => words
                        .iter()
                        .map(|w| {
                            let lo = w.to_lowercase();
                            let mut c = lo.chars();
                            let f = c
                                .next()
                                .map(|x| x.to_uppercase().collect::<String>())
                                .unwrap_or_default();
                            format!("{f}{}", c.collect::<String>())
                        })
                        .collect::<Vec<_>>()
                        .join(""),
                };
                if joined.chars().count() >= 2 {
                    let tag = format!("#{joined}");
                    if seen.insert(tag.to_lowercase()) {
                        tags.push(tag);
                    }
                }
            }

            // Also include meaningful individual words (>= 2 chars) if phrase count < n
            if tags.len() < n {
                for w in t.split(|c: char| !c.is_alphanumeric()) {
                    let clean = super::case_style::fold_case(w).trim().to_lowercase();
                    if clean.chars().count() >= 3 {
                        let tag = format!("#{clean}");
                        if seen.insert(tag.to_lowercase()) {
                            tags.push(tag);
                            if tags.len() >= n {
                                break;
                            }
                        }
                    }
                }
            }
            tags.truncate(n);
            json!({"tags": tags, "text": tags.join(" "), "count": tags.len()})
        }
        _ => {
            // chia-bai-thanh-thread
            let platform = str_field(input, &["platform"])
                .unwrap_or("x")
                .to_ascii_lowercase();
            let default_limit = match platform.as_str() {
                "threads" | "mastodon" => 500,
                "bluesky" => 300,
                _ => 280,
            };
            let limit = u64_or(input, "limit", default_limit).clamp(40, 2000) as usize;
            let numbering = bool_or(input, "numbering", true);
            let reserve = if numbering { 8 } else { 0 };
            let eff_limit = limit.saturating_sub(reserve).max(20);
            let measure = |s: &str| -> usize {
                if platform == "x" || platform == "twitter" {
                    super::stats_diff::x_weighted_len(s)
                } else {
                    s.graphemes(true).count()
                }
            };

            let mut chunks: Vec<String> = Vec::new();
            let mut cur = String::new();
            for para in t.replace("\r\n", "\n").split("\n\n") {
                let p = para.trim();
                if p.is_empty() {
                    continue;
                }
                if !cur.is_empty() && measure(&format!("{cur}\n\n{p}")) <= eff_limit {
                    cur.push_str("\n\n");
                    cur.push_str(p);
                    continue;
                }
                if !cur.is_empty() {
                    chunks.push(std::mem::take(&mut cur));
                }
                if measure(p) <= eff_limit {
                    cur = p.to_owned();
                    continue;
                }
                for word in p.split_whitespace() {
                    if !cur.is_empty() && measure(&format!("{cur} {word}")) > eff_limit {
                        chunks.push(std::mem::take(&mut cur));
                    }
                    if !cur.is_empty() {
                        cur.push(' ');
                    }
                    cur.push_str(word);
                }
            }
            if !cur.is_empty() {
                chunks.push(cur);
            }
            let total = chunks.len();
            let parts: Vec<String> = if numbering && total > 1 {
                chunks
                    .into_iter()
                    .enumerate()
                    .map(|(i, body)| format!("[{}/{}] {}", i + 1, total, body))
                    .collect()
            } else {
                chunks
            };
            json!({"parts": parts, "count": parts.len(), "limit": limit, "platform": platform})
        }
    }
}
