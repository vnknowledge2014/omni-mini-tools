//! Line transforms (incl. true Vietnamese collation), HTML stripping, text cleanup, and extractors.

use crate::common::*;
use rand::seq::SliceRandom as _;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::LazyLock;
use unicode_segmentation::UnicodeSegmentation;

static RE_STRIP_HTML: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<script.*?</script>|<style.*?</style>|<[^>]+>").expect("regex")
});
static RE_BLOCK_TAGS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(?:/?(?:p|div|h[1-6]|li|tr|blockquote|section|article|header|footer|pre)|br\s*/?)[^>]*>").expect("regex")
});
static RE_EMAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}").expect("regex"));
static RE_URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://[^\s<>"']+"#).expect("regex"));
static RE_BARE_DOMAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(?:[a-zA-Z0-9-]+\.)+(?:vn|com|net|org|io|dev|ai|edu|gov|co|info|app)\b(?:/[^\s<>,;]*)?",
    )
    .expect("regex")
});
static RE_MD_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\((https?://[^)\s]+)\)").expect("regex"));
static RE_MD_LINK_ALL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(!?)\[([^\]]*)\]\(([^)\s]+)\)").expect("regex"));
// Covers 0xxx (10 digits), 02x (10-11 digits), +84 / 84 prefixes, and 1800/1900 hotlines.
static RE_PHONE_VN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:\+?84[\s.-]?|0)(?:2\d[\s.-]?\d{3,4}[\s.-]?\d{4}|[35789]\d{2}[\s.-]?\d{3}[\s.-]?\d{3})|\b1[89]00[\s.-]?\d{4,6}\b")
        .expect("regex")
});
static RE_HASHTAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[^\p{L}\p{N}_.])#[\p{L}\p{N}_]+").expect("regex"));
static RE_MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[^\p{L}\p{N}_.])@[\p{L}\p{N}_]+").expect("regex"));
static RE_NUMBER_DEFAULT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[^\d.])(-?\d+(?:[.,]\d+)?)").expect("regex"));
static RE_NUMBER_VI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^\d.])(-?\d{1,3}(?:\.\d{3})+(?:,\d+)?|-?\d+(?:,\d+)?)").expect("regex")
});
static RE_NUMBER_EN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^\d.])(-?\d{1,3}(?:,\d{3})+(?:\.\d+)?|-?\d+(?:\.\d+)?)").expect("regex")
});

// ---------------------------------------------------------------------------
// Vietnamese alphabetical collation key (a < ă < â < b < c < d < đ < e < ê ... o < ô < ơ ... u < ư ... z)
// ---------------------------------------------------------------------------

fn vi_char_weight(c: char) -> (u8, u16, u8, u32) {
    // Primary base bucket (Vietnamese alphabet order), secondary diacritic/base-vowel variant,
    // tertiary tone mark (0=ngang, 1=huyền, 2=hỏi, 3=ngã, 4=sắc, 5=nặng), quaternary case.
    let is_upper = if c.is_uppercase() { 1u32 } else { 0u32 };
    let lo = c.to_lowercase().next().unwrap_or(c);
    let (base, vowel_var, tone): (u8, u16, u8) = match lo {
        'a' => (b'a', 0, 0),
        'à' => (b'a', 0, 1),
        'ả' => (b'a', 0, 2),
        'ã' => (b'a', 0, 3),
        'á' => (b'a', 0, 4),
        'ạ' => (b'a', 0, 5),
        'ă' => (b'a', 1, 0),
        'ằ' => (b'a', 1, 1),
        'ẳ' => (b'a', 1, 2),
        'ẵ' => (b'a', 1, 3),
        'ắ' => (b'a', 1, 4),
        'ặ' => (b'a', 1, 5),
        'â' => (b'a', 2, 0),
        'ầ' => (b'a', 2, 1),
        'ẩ' => (b'a', 2, 2),
        'ẫ' => (b'a', 2, 3),
        'ấ' => (b'a', 2, 4),
        'ậ' => (b'a', 2, 5),
        'd' => (b'd', 0, 0),
        'đ' => (b'd', 1, 0),
        'e' => (b'e', 0, 0),
        'è' => (b'e', 0, 1),
        'ẻ' => (b'e', 0, 2),
        'ẽ' => (b'e', 0, 3),
        'é' => (b'e', 0, 4),
        'ẹ' => (b'e', 0, 5),
        'ê' => (b'e', 1, 0),
        'ề' => (b'e', 1, 1),
        'ể' => (b'e', 1, 2),
        'ễ' => (b'e', 1, 3),
        'ế' => (b'e', 1, 4),
        'ệ' => (b'e', 1, 5),
        'i' => (b'i', 0, 0),
        'ì' => (b'i', 0, 1),
        'ỉ' => (b'i', 0, 2),
        'ĩ' => (b'i', 0, 3),
        'í' => (b'i', 0, 4),
        'ị' => (b'i', 0, 5),
        'o' => (b'o', 0, 0),
        'ò' => (b'o', 0, 1),
        'ỏ' => (b'o', 0, 2),
        'õ' => (b'o', 0, 3),
        'ó' => (b'o', 0, 4),
        'ọ' => (b'o', 0, 5),
        'ô' => (b'o', 1, 0),
        'ồ' => (b'o', 1, 1),
        'ổ' => (b'o', 1, 2),
        'ỗ' => (b'o', 1, 3),
        'ố' => (b'o', 1, 4),
        'ộ' => (b'o', 1, 5),
        'ơ' => (b'o', 2, 0),
        'ờ' => (b'o', 2, 1),
        'ở' => (b'o', 2, 2),
        'ỡ' => (b'o', 2, 3),
        'ớ' => (b'o', 2, 4),
        'ợ' => (b'o', 2, 5),
        'u' => (b'u', 0, 0),
        'ù' => (b'u', 0, 1),
        'ủ' => (b'u', 0, 2),
        'ũ' => (b'u', 0, 3),
        'ú' => (b'u', 0, 4),
        'ụ' => (b'u', 0, 5),
        'ư' => (b'u', 1, 0),
        'ừ' => (b'u', 1, 1),
        'ử' => (b'u', 1, 2),
        'ữ' => (b'u', 1, 3),
        'ứ' => (b'u', 1, 4),
        'ự' => (b'u', 1, 5),
        'y' => (b'y', 0, 0),
        'ỳ' => (b'y', 0, 1),
        'ỷ' => (b'y', 0, 2),
        'ỹ' => (b'y', 0, 3),
        'ý' => (b'y', 0, 4),
        'ỵ' => (b'y', 0, 5),
        c if c.is_ascii_lowercase() => (c as u8, 0, 0),
        other => (0xFF, (other as u32).min(u16::MAX as u32) as u16, 0),
    };
    (base, vowel_var, tone, is_upper)
}

fn vi_cmp(a: &str, b: &str, case_sensitive: bool) -> std::cmp::Ordering {
    let wa: Vec<_> = a.chars().map(vi_char_weight).collect();
    let wb: Vec<_> = b.chars().map(vi_char_weight).collect();
    // Primary: (base, vowel_var) -> keeps `ă < â`, `đ > d`, `ô < ơ`, `ê > e`, `ư > u` before comparing next char!
    for (ca, cb) in wa.iter().zip(wb.iter()) {
        let o = ca.0.cmp(&cb.0).then_with(|| ca.1.cmp(&cb.1));
        if o != std::cmp::Ordering::Equal {
            return o;
        }
    }
    let len_o = wa.len().cmp(&wb.len());
    if len_o != std::cmp::Ordering::Equal {
        return len_o;
    }
    // Secondary: tone mark
    for (ca, cb) in wa.iter().zip(wb.iter()) {
        let o = ca.2.cmp(&cb.2);
        if o != std::cmp::Ordering::Equal {
            return o;
        }
    }
    if case_sensitive {
        for (ca, cb) in wa.iter().zip(wb.iter()) {
            let o = ca.3.cmp(&cb.3);
            if o != std::cmp::Ordering::Equal {
                return o;
            }
        }
    }
    a.cmp(b)
}

fn natural_cmp(a: &str, b: &str, case_sensitive: bool) -> std::cmp::Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ia.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    ia.next();
                }
                let mut nb = String::new();
                while let Some(c) = ib.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(c);
                    ib.next();
                }
                let va = na.trim_start_matches('0');
                let vb = nb.trim_start_matches('0');
                let o = va.len().cmp(&vb.len()).then_with(|| va.cmp(vb));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(_), Some(_)) => {
                let mut sa = String::new();
                while let Some(c) = ia.peek().copied().filter(|c| !c.is_ascii_digit()) {
                    sa.push(c);
                    ia.next();
                }
                let mut sb = String::new();
                while let Some(c) = ib.peek().copied().filter(|c| !c.is_ascii_digit()) {
                    sb.push(c);
                    ib.next();
                }
                let o = vi_cmp(&sa, &sb, case_sensitive);
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
        }
    }
}

pub(super) fn line_transform(slug: &str, input: &Value, t: &str) -> Value {
    match slug {
        "xoa-dong-trung-lap" => {
            let case_sensitive = bool_or(input, "case_sensitive", true);
            let ignore_ws = bool_or(input, "ignore_whitespace", true);
            let mut seen = HashSet::new();
            let out: Vec<String> = t
                .lines()
                .filter_map(|l| {
                    let s = if ignore_ws { l.trim() } else { l };
                    if ignore_ws && s.is_empty() {
                        return None;
                    }
                    let key = if case_sensitive {
                        s.to_owned()
                    } else {
                        s.to_lowercase()
                    };
                    if seen.insert(key) {
                        Some(s.to_owned())
                    } else {
                        None
                    }
                })
                .collect();
            json!({"text": out.join("\n")})
        }
        "xoa-dong-trong" => {
            let keep_one = bool_or(input, "keep_one", false);
            if keep_one {
                let mut out = Vec::new();
                let mut prev_blank = false;
                for l in t.lines() {
                    if l.trim().is_empty() {
                        if !prev_blank {
                            out.push("");
                            prev_blank = true;
                        }
                    } else {
                        out.push(l);
                        prev_blank = false;
                    }
                }
                json!({"text": out.join("\n")})
            } else {
                json!({"text": t.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n")})
            }
        }
        "xoa-khoang-trang-thua" => {
            let out = t
                .split('\n')
                .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join("\n");
            json!({"text": out})
        }
        "cat-khoang-trang-dau-cuoi" => {
            let whole = bool_or(input, "whole", false);
            let side = str_field(input, &["side", "mode"]).unwrap_or("both");
            let trim_fn = |s: &str| -> String {
                match side {
                    "start" | "left" => s.trim_start().to_owned(),
                    "end" | "right" => s.trim_end().to_owned(),
                    _ => s.trim().to_owned(),
                }
            };
            let out = if whole {
                trim_fn(t)
            } else {
                t.split('\n').map(trim_fn).collect::<Vec<_>>().join("\n")
            };
            json!({"text": out})
        }
        "dao-nguoc-dong" => {
            let mode = str_field(input, &["mode"]).unwrap_or("lines");
            let out = match mode {
                "words" => t
                    .split('\n')
                    .map(|l| l.split_whitespace().rev().collect::<Vec<_>>().join(" "))
                    .collect::<Vec<_>>()
                    .join("\n"),
                "chars" | "characters" => t.graphemes(true).rev().collect::<String>(),
                _ => t.split('\n').rev().collect::<Vec<_>>().join("\n"),
            };
            json!({"text": out})
        }
        "xao-tron-dong" => {
            let mut v: Vec<&str> = t.lines().collect();
            let seed = u64_or(input, "seed", 42);
            let mut rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(seed);
            v.shuffle(&mut rng);
            json!({"text": v.join("\n"), "seed": seed})
        }
        "sap-xep-dong" => {
            let mut v: Vec<&str> = t.lines().collect();
            let desc = bool_or(input, "descending", false) || bool_or(input, "reverse", false);
            let numeric = bool_or(input, "numeric", false);
            let case_sensitive = bool_or(input, "case_sensitive", false);
            let unique = bool_or(input, "unique", false);
            let by_length = bool_or(input, "by_length", false);

            if by_length {
                v.sort_by(|a, b| {
                    a.chars()
                        .count()
                        .cmp(&b.chars().count())
                        .then_with(|| vi_cmp(a, b, case_sensitive))
                });
            } else if numeric {
                v.sort_by(|a, b| natural_cmp(a, b, case_sensitive));
            } else {
                v.sort_by(|a, b| vi_cmp(a, b, case_sensitive));
            }
            if desc {
                v.reverse();
            }
            if unique {
                let mut seen = HashSet::new();
                v.retain(|line| {
                    let k = if case_sensitive {
                        (*line).to_owned()
                    } else {
                        line.to_lowercase()
                    };
                    seen.insert(k)
                });
            }
            json!({"text": v.join("\n")})
        }
        "danh-so-dong" => {
            let start = u64_or(input, "start", 1);
            let sep = str_field(input, &["separator"]).unwrap_or(". ");
            let pad = bool_or(input, "zero_pad", false);
            let total = t.lines().count();
            let width = if pad {
                (start + total as u64).to_string().len()
            } else {
                1
            };
            let mut out = t
                .lines()
                .enumerate()
                .map(|(i, l)| format!("{:0width$}{}{}", start + i as u64, sep, l, width = width))
                .collect::<Vec<_>>()
                .join("\n");
            if t.ends_with('\n') && !out.is_empty() {
                out.push('\n');
            }
            json!({"text": out})
        }
        "xoa-the-html" => {
            let keep_newlines = bool_or(input, "keep_newlines", false);
            let pre = if keep_newlines {
                RE_BLOCK_TAGS.replace_all(t, "\n").into_owned()
            } else {
                t.to_owned()
            };
            let out = RE_STRIP_HTML.replace_all(&pre, "");
            let decoded = super::codecs::html_escape_decode(&out);
            let cleaned = if keep_newlines {
                decoded
                    .lines()
                    .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .trim()
                    .to_owned()
            } else {
                decoded.split_whitespace().collect::<Vec<_>>().join(" ")
            };
            json!({"text": cleaned})
        }
        _ => {
            // lam-sach-van-ban
            let mut s = t.replace(
                [
                    '\u{feff}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{00ad}', '\r',
                ],
                "",
            );
            s = s.replace(['\u{00a0}', '\u{3000}'], " ");
            if bool_or(input, "straight_quotes", false) {
                s = super::case_style::smart_quotes_opts(&s, "en", true);
            }
            let out: String = s
                .lines()
                .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join("\n");
            json!({"text": out.trim().to_owned()})
        }
    }
}

fn trim_balanced_url(raw: &str) -> String {
    let mut s = raw.trim_end_matches(['.', ',', ';', '!', '?']).to_owned();
    while s.ends_with(')') {
        let open = s.matches('(').count();
        let close = s.matches(')').count();
        if close > open {
            s.pop();
        } else {
            break;
        }
    }
    s
}

fn format_vn_phone(digits_orig: &str, fmt: &str) -> String {
    // Normalize +84 / 84 prefix to local `0` for Vietnamese numbers
    let local = if let Some(rest) = digits_orig.strip_prefix("84") {
        if rest.starts_with('2')
            || (rest.len() == 9 && matches!(rest.chars().next(), Some('3' | '5' | '7' | '8' | '9')))
        {
            format!("0{rest}")
        } else {
            digits_orig.to_owned()
        }
    } else {
        digits_orig.to_owned()
    };

    match fmt {
        "e164" => {
            if let Some(rest) = local.strip_prefix('0') {
                format!("+84{rest}")
            } else {
                local
            }
        }
        "digits" | "compact" => local,
        _ => {
            // Canonical human grouping: 0912 345 678 / 024 3825 1234 / 1800 1090
            if (local.starts_with("1800") || local.starts_with("1900")) && local.len() >= 8 {
                format!("{} {}", &local[..4], &local[4..])
            } else if local.starts_with("02") && local.len() == 11 {
                format!("{} {} {}", &local[..3], &local[3..7], &local[7..])
            } else if local.starts_with("02") && local.len() == 10 {
                format!("{} {} {}", &local[..3], &local[3..6], &local[6..])
            } else if local.len() == 10 {
                format!("{} {} {}", &local[..4], &local[4..7], &local[7..])
            } else {
                local
            }
        }
    }
}

pub(super) fn extract_tool(slug: &str, input: &Value, t: &str) -> Value {
    match slug {
        "loc-email-tu-van-ban" => {
            let preserve_case = bool_or(input, "preserve_case", false);
            let domain_only = bool_or(input, "domain_only", false);
            let dedupe = bool_or(input, "dedupe", true);
            let mut seen = HashSet::new();
            let v: Vec<String> = RE_EMAIL
                .find_iter(t)
                .filter_map(|m| {
                    let s = if preserve_case {
                        m.as_str().to_owned()
                    } else {
                        m.as_str().to_lowercase()
                    };
                    let item = if domain_only {
                        s.split_once('@').map(|(_, d)| d.to_owned())?
                    } else {
                        s
                    };
                    if !dedupe || seen.insert(item.clone()) {
                        Some(item)
                    } else {
                        None
                    }
                })
                .collect();
            json!({"items": v})
        }
        "loc-link-tu-van-ban" => {
            let domain_only = bool_or(input, "domain_only", false);
            let bare_domains = bool_or(input, "include_bare_domains", false);
            let mut seen = HashSet::new();
            let mut v: Vec<String> = RE_URL
                .find_iter(t)
                .filter_map(|m| {
                    let cleaned = trim_balanced_url(m.as_str());
                    let item = if domain_only {
                        url::Url::parse(&cleaned).ok()?.host_str()?.to_owned()
                    } else {
                        cleaned
                    };
                    if seen.insert(item.clone()) {
                        Some(item)
                    } else {
                        None
                    }
                })
                .collect();
            if bare_domains {
                for m in RE_BARE_DOMAIN.find_iter(t) {
                    let s = m.as_str().to_owned();
                    let item = if domain_only {
                        s.split('/').next().unwrap_or(&s).to_owned()
                    } else {
                        s
                    };
                    if seen.insert(item.clone()) {
                        v.push(item);
                    }
                }
            }
            json!({"items": v})
        }
        "loc-link-markdown" => {
            let include_images = bool_or(input, "include_images", false);
            let include_relative = bool_or(input, "include_relative", false);
            // Strip fenced code blocks before scanning Markdown links
            let mut filtered = String::new();
            let mut in_fence = false;
            for line in t.lines() {
                if line.trim_start().starts_with("```") {
                    in_fence = !in_fence;
                    continue;
                }
                if !in_fence {
                    filtered.push_str(line);
                    filtered.push('\n');
                }
            }
            let mut seen = HashSet::new();
            let mut items = Vec::new();
            let mut links = Vec::new();
            if include_images || include_relative {
                for c in RE_MD_LINK_ALL.captures_iter(&filtered) {
                    let is_img = !c[1].is_empty();
                    if is_img && !include_images {
                        continue;
                    }
                    let url_s = c[3].to_owned();
                    if !include_relative
                        && !url_s.starts_with("http://")
                        && !url_s.starts_with("https://")
                    {
                        continue;
                    }
                    if seen.insert(url_s.clone()) {
                        links.push(
                            json!({"title": c[2].to_owned(), "url": url_s, "is_image": is_img}),
                        );
                        items.push(url_s);
                    }
                }
            } else {
                for c in RE_MD_LINK.captures_iter(&filtered) {
                    let url_s = c[2].to_owned();
                    if seen.insert(url_s.clone()) {
                        links.push(json!({"title": c[1].to_owned(), "url": url_s}));
                        items.push(url_s);
                    }
                }
            }
            json!({"items": items, "links": links})
        }
        "loc-so-dien-thoai" => {
            let fmt = str_field(input, &["format"])
                .unwrap_or("local")
                .to_ascii_lowercase();
            let dedupe = bool_or(input, "dedupe", true);
            let mut seen = HashSet::new();
            let v: Vec<String> = RE_PHONE_VN
                .find_iter(t)
                .filter_map(|m| {
                    if fmt == "raw" {
                        let s = m.as_str().trim().to_owned();
                        if !dedupe || seen.insert(s.clone()) {
                            Some(s)
                        } else {
                            None
                        }
                    } else {
                        let digits: String =
                            m.as_str().chars().filter(|c| c.is_ascii_digit()).collect();
                        let out = format_vn_phone(&digits, &fmt);
                        if !dedupe || seen.insert(out.clone()) {
                            Some(out)
                        } else {
                            None
                        }
                    }
                })
                .collect();
            json!({"items": v})
        }
        "loc-hashtag" => {
            let strip = bool_or(input, "strip_hash", false);
            let preserve_case = bool_or(input, "preserve_case", false);
            let allow_digits_only = bool_or(input, "allow_digits_only", true);
            let mut seen = HashSet::new();
            let v: Vec<String> = RE_HASHTAG
                .find_iter(t)
                .filter_map(|m| {
                    let raw = m.as_str().trim_start_matches(|c: char| c != '#');
                    let body = raw.strip_prefix('#').unwrap_or(raw);
                    if !allow_digits_only && body.chars().all(|c| c.is_ascii_digit()) {
                        return None;
                    }
                    let tag = if strip {
                        body.to_owned()
                    } else {
                        raw.to_owned()
                    };
                    let s = if preserve_case {
                        tag
                    } else {
                        tag.to_lowercase()
                    };
                    if seen.insert(s.clone()) {
                        Some(s)
                    } else {
                        None
                    }
                })
                .collect();
            json!({"items": v})
        }
        "loc-mention" => {
            let strip = bool_or(input, "strip_at", false);
            let preserve_case = bool_or(input, "preserve_case", false);
            let mut seen = HashSet::new();
            let v: Vec<String> = RE_MENTION
                .find_iter(t)
                .filter_map(|m| {
                    let raw = m.as_str().trim_start_matches(|c: char| c != '@');
                    let base = if strip {
                        raw.strip_prefix('@').unwrap_or(raw).to_owned()
                    } else {
                        raw.to_owned()
                    };
                    let s = if preserve_case {
                        base
                    } else {
                        base.to_lowercase()
                    };
                    if seen.insert(s.clone()) {
                        Some(s)
                    } else {
                        None
                    }
                })
                .collect();
            json!({"items": v})
        }
        _ => {
            // loc-so-tu-van-ban
            let locale = str_field(input, &["locale"])
                .unwrap_or("")
                .to_ascii_lowercase();
            let integers_only = bool_or(input, "integers_only", false);
            let mut seen = HashSet::new();
            let mut items: Vec<String> = Vec::new();
            let mut nums: Vec<f64> = Vec::new();

            let re = match locale.as_str() {
                "vi" => &*RE_NUMBER_VI,
                "en" => &*RE_NUMBER_EN,
                _ => &*RE_NUMBER_DEFAULT,
            };
            for cap in re.captures_iter(t) {
                let Some(m) = cap.get(1) else { continue };
                let normalized = match locale.as_str() {
                    "vi" => m.as_str().replace('.', "").replace(',', "."),
                    "en" => m.as_str().replace(',', ""),
                    _ => m.as_str().replace(',', "."),
                };
                if let Ok(n) = normalized.parse::<f64>() {
                    if integers_only && n.fract() != 0.0 {
                        continue;
                    }
                    let s = format!("{n}");
                    if seen.insert(s.clone()) {
                        items.push(s);
                        nums.push(n);
                    }
                }
            }
            let sum: f64 = nums.iter().sum();
            let avg = if nums.is_empty() {
                0.0
            } else {
                sum / nums.len() as f64
            };
            json!({"items": items, "count": items.len(), "sum": sum, "avg": avg})
        }
    }
}
