//! Text encryption/decryption (`OMNIU1.`), find & replace (diacritic/whole-word/batch), and Luhn+CCCD PII redaction.

use crate::common::*;
use omni_utility_core::{Result, ToolError, ToolOutput};
use regex::{Regex, RegexBuilder};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;
use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;

static RE_SENS_EMAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").expect("regex"));
static RE_SENS_URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://[^\s<>\x22']+").expect("regex"));
static RE_SENS_CARD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\d(?:[ -]?\d){12,18}\b").expect("regex"));
static RE_SENS_CCCD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b0\d{11}\b").expect("regex"));
static RE_SENS_PHONE_INTL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\+84(?:[\s.-]?)(?:3|5|7|8|9|2\d)(?:[\s.-]?\d){7,9}\b").expect("regex")
});
static RE_SENS_PHONE_LOCAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:0(?:3|5|7|8|9)\d(?:[ .-]?\d){7}|02\d(?:[ .-]?\d){8,9})\b").expect("regex")
});
static RE_SENS_IP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(?:(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)\.){3}(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)\b",
    )
    .expect("regex")
});
static RE_SENS_PASSPORT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[A-Z]\d{7,8}\b").expect("regex"));
static RE_SENS_MST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\d{10}(?:-\d{3})?\b").expect("regex"));
static RE_SENS_MONEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b\d{1,3}(?:[.,]\d{3})+(?:\s*(?:đ|vnđ|vnd|usd|\$))\b").expect("regex")
});

pub(super) fn crypto_tool(slug: &str, input: &Value, t: &str) -> Result<ToolOutput> {
    let password = str_field(input, &["password", "passphrase"])
        .ok_or_else(|| ToolError::field("password", "thiếu mật khẩu"))?;
    if password.is_empty() {
        return Err(ToolError::field("password", "mật khẩu không được rỗng"));
    }
    let payload = if slug == "encrypt-text" {
        crate::crypto::encrypt_text(password, t)?
    } else {
        crate::crypto::decrypt_text(password, t)?
    };
    Ok(ToolOutput::json(json!({ "text": payload })))
}

#[derive(Clone, Copy)]
struct FoldedUnit {
    ch: char,
    orig_start: usize,
    orig_end: usize,
}

fn is_combining_mark(c: char) -> bool {
    matches!(
        get_general_category(c),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    )
}

fn fold_char_unit(c: char, case_sensitive: bool, diacritic_insensitive: bool) -> Vec<char> {
    let base_chars: Vec<char> = if diacritic_insensitive {
        match c {
            'đ' => vec!['d'],
            'Đ' => vec!['D'],
            _ => c
                .to_string()
                .nfd()
                .filter(|&x| !is_combining_mark(x))
                .collect(),
        }
    } else {
        vec![c]
    };
    if case_sensitive {
        base_chars
    } else {
        base_chars
            .into_iter()
            .flat_map(|x| x.to_lowercase())
            .collect()
    }
}

fn build_folded_units(
    hay: &str,
    case_sensitive: bool,
    diacritic_insensitive: bool,
) -> Vec<FoldedUnit> {
    let mut units = Vec::with_capacity(hay.len());
    for (idx, c) in hay.char_indices() {
        let end = idx + c.len_utf8();
        if diacritic_insensitive && is_combining_mark(c) {
            if let Some(last) = units.last_mut() {
                let last: &mut FoldedUnit = last;
                last.orig_end = end;
            }
            continue;
        }
        for fc in fold_char_unit(c, case_sensitive, diacritic_insensitive) {
            units.push(FoldedUnit {
                ch: fc,
                orig_start: idx,
                orig_end: end,
            });
        }
    }
    units
}

fn fold_needle(needle: &str, case_sensitive: bool, diacritic_insensitive: bool) -> Vec<char> {
    let mut out = Vec::with_capacity(needle.len());
    for c in needle.chars() {
        if diacritic_insensitive && is_combining_mark(c) {
            continue;
        }
        out.extend(fold_char_unit(c, case_sensitive, diacritic_insensitive));
    }
    out
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn replace_literal(
    hay: &str,
    find: &str,
    replace: &str,
    case_sensitive: bool,
    whole_word: bool,
    diacritic_insensitive: bool,
) -> (String, usize) {
    if find.is_empty() {
        return (hay.to_owned(), 0);
    }
    if case_sensitive && !whole_word && !diacritic_insensitive {
        let mut out = String::with_capacity(hay.len());
        let mut count = 0usize;
        let mut last = 0usize;
        for (start, part) in hay.match_indices(find) {
            out.push_str(&hay[last..start]);
            out.push_str(replace);
            last = start + part.len();
            count += 1;
        }
        out.push_str(&hay[last..]);
        return (out, count);
    }

    let units = build_folded_units(hay, case_sensitive, diacritic_insensitive);
    let needle = fold_needle(find, case_sensitive, diacritic_insensitive);
    if needle.is_empty() || units.len() < needle.len() {
        return (hay.to_owned(), 0);
    }

    let mut out = String::with_capacity(hay.len());
    let mut last_orig = 0usize;
    let mut count = 0usize;
    let mut i = 0usize;
    let nlen = needle.len();
    while i + nlen <= units.len() {
        let matched = units[i..i + nlen]
            .iter()
            .zip(needle.iter())
            .all(|(u, &nc)| u.ch == nc);
        if matched {
            let word_ok = if whole_word {
                let left_ok = i == 0 || !is_word_char(units[i - 1].ch);
                let right_ok = i + nlen == units.len() || !is_word_char(units[i + nlen].ch);
                left_ok && right_ok
            } else {
                true
            };
            if word_ok {
                let orig_start = units[i].orig_start;
                let orig_end = units[i + nlen - 1].orig_end;
                out.push_str(&hay[last_orig..orig_start]);
                out.push_str(replace);
                last_orig = orig_end;
                count += 1;
                i += nlen;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&hay[last_orig..]);
    (out, count)
}

pub(super) fn replace_tool(input: &Value, t: &str) -> Result<Value> {
    let use_regex = bool_or(input, "regex", false);
    let case_sensitive = bool_or(input, "case_sensitive", true);
    let whole_word = bool_or(input, "whole_word", false);
    let multiline = bool_or(input, "multiline", false);
    let diacritic_insensitive = bool_or(input, "diacritic_insensitive", false);

    let mut pairs: Vec<(String, String)> = Vec::new();
    if let Some(arr) = input.get("pairs").and_then(Value::as_array) {
        for item in arr {
            if let Some(f) = item
                .get("find")
                .or_else(|| item.get("search"))
                .or_else(|| item.get("pattern"))
                .and_then(Value::as_str)
            {
                let r = item
                    .get("replace")
                    .or_else(|| item.get("replacement"))
                    .or_else(|| item.get("with"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                pairs.push((f.to_owned(), r.to_owned()));
            }
        }
    }
    if pairs.is_empty() {
        let find = str_field(input, &["find", "search", "pattern"])
            .ok_or_else(|| ToolError::field("find", "thiếu chuỗi tìm"))?;
        let replace = str_field(input, &["replace", "replacement", "with"]).unwrap_or("");
        pairs.push((find.to_owned(), replace.to_owned()));
    }

    let mut cur = t.to_owned();
    let mut total_replacements = 0usize;
    for (find, replace) in &pairs {
        if use_regex {
            let pat = if whole_word {
                format!(r"\b(?:{find})\b")
            } else {
                find.clone()
            };
            let re = RegexBuilder::new(&pat)
                .case_insensitive(!case_sensitive)
                .multi_line(multiline)
                .build()
                .map_err(|e| ToolError::field("find", format!("regex không hợp lệ: {e}")))?;
            let count = re.find_iter(&cur).count();
            cur = re.replace_all(&cur, replace.as_str()).into_owned();
            total_replacements += count;
        } else {
            let (next, count) = replace_literal(
                &cur,
                find,
                replace,
                case_sensitive,
                whole_word,
                diacritic_insensitive,
            );
            cur = next;
            total_replacements += count;
        }
    }

    Ok(json!({ "text": cur, "replacements": total_replacements }))
}

fn luhn_valid(digits: &str) -> bool {
    let bytes = digits.as_bytes();
    if !(13..=19).contains(&bytes.len()) {
        return false;
    }
    let mut sum = 0u32;
    let mut double = false;
    for &b in bytes.iter().rev() {
        let Some(d) = (b as char).to_digit(10) else {
            return false;
        };
        let v = if double {
            let dd = d * 2;
            if dd > 9 {
                dd - 9
            } else {
                dd
            }
        } else {
            d
        };
        sum += v;
        double = !double;
    }
    sum.is_multiple_of(10)
}

#[derive(Clone)]
struct RedactSpan {
    start: usize,
    end: usize,
    priority: u8,
    cat_key: &'static str,
    tag: &'static str,
}

fn render_mask(orig: &str, cat: &str, tag: &str, mask_style: &str) -> String {
    match mask_style {
        "stars" | "asterisk" => "*".repeat(orig.chars().count().max(3)),
        "partial" => match cat {
            "email" => {
                if let Some((local, dom)) = orig.split_once('@') {
                    let prefix: String = local.chars().take(1).collect();
                    format!("{prefix}***@{dom}")
                } else {
                    "***".to_owned()
                }
            }
            "card" => {
                let digits: String = orig.chars().filter(|c| c.is_ascii_digit()).collect();
                let tail: String = digits
                    .chars()
                    .rev()
                    .take(4)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                format!("**** **** **** {tail}")
            }
            "phone" | "national_id" => {
                let tail: String = orig
                    .chars()
                    .rev()
                    .take(4)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                let stars = orig.chars().count().saturating_sub(4).max(4);
                format!("{}{tail}", "*".repeat(stars))
            }
            "ip" => {
                let parts: Vec<&str> = orig.split('.').collect();
                if parts.len() == 4 {
                    format!("{}.{}.*.*", parts[0], parts[1])
                } else {
                    "*.*.*.*".to_owned()
                }
            }
            _ => {
                let first: String = orig.chars().take(1).collect();
                let stars = orig.chars().count().saturating_sub(1).max(2);
                format!("{first}{}", "*".repeat(stars))
            }
        },
        _ => tag.to_owned(),
    }
}

fn push_regex_spans(
    t: &str,
    re: &Regex,
    prio: u8,
    cat: &'static str,
    tag: &'static str,
    out: &mut Vec<RedactSpan>,
) {
    for m in re.find_iter(t) {
        out.push(RedactSpan {
            start: m.start(),
            end: m.end(),
            priority: prio,
            cat_key: cat,
            tag,
        });
    }
}

pub(super) fn redact_tool(input: &Value, t: &str) -> Value {
    let keywords: Vec<String> = input
        .get("keywords")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let mask_style = str_field(input, &["mask_style", "style"])
        .unwrap_or("tag")
        .to_ascii_lowercase();
    let luhn_check = bool_or(input, "luhn_check", true);
    let diacritic_kw = bool_or(input, "diacritic_insensitive", false);

    let active_cats: HashSet<String> = input
        .get("categories")
        .and_then(Value::as_array)
        .map(|arr| {
            let mut s = HashSet::new();
            for item in arr.iter().filter_map(Value::as_str) {
                let lc = item.to_ascii_lowercase();
                if lc == "all" {
                    for k in [
                        "email",
                        "card",
                        "national_id",
                        "phone",
                        "ip",
                        "passport",
                        "url",
                        "tax_id",
                        "money",
                    ] {
                        s.insert(k.to_owned());
                    }
                } else {
                    s.insert(lc);
                }
            }
            s
        })
        .unwrap_or_else(|| {
            ["email", "card", "national_id", "phone", "ip"]
                .into_iter()
                .map(ToOwned::to_owned)
                .collect()
        });
    let has = |k: &str| active_cats.contains(k);

    let mut candidates: Vec<RedactSpan> = Vec::new();

    if has("url") {
        push_regex_spans(t, &RE_SENS_URL, 1, "url", "[URL]", &mut candidates);
    }
    if has("email") {
        push_regex_spans(t, &RE_SENS_EMAIL, 2, "email", "[EMAIL]", &mut candidates);
    }
    if has("card") {
        for m in RE_SENS_CARD.find_iter(t) {
            let digits: String = m.as_str().chars().filter(|c| c.is_ascii_digit()).collect();
            if (13..=19).contains(&digits.len()) && (!luhn_check || luhn_valid(&digits)) {
                candidates.push(RedactSpan {
                    start: m.start(),
                    end: m.end(),
                    priority: 3,
                    cat_key: "card",
                    tag: "[SỐ THẺ]",
                });
            }
        }
    }
    if has("phone") {
        push_regex_spans(t, &RE_SENS_PHONE_INTL, 4, "phone", "[SĐT]", &mut candidates);
    }
    if has("national_id") {
        for m in RE_SENS_CCCD.find_iter(t) {
            let prev_is_plus = t[..m.start()].ends_with('+');
            if !prev_is_plus {
                candidates.push(RedactSpan {
                    start: m.start(),
                    end: m.end(),
                    priority: 5,
                    cat_key: "national_id",
                    tag: "[SỐ GIẤY TỜ]",
                });
            }
        }
    }
    if has("phone") {
        for m in RE_SENS_PHONE_LOCAL.find_iter(t) {
            let digits_count = m.as_str().chars().filter(|c| c.is_ascii_digit()).count();
            let after_digit = t[m.end()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit());
            if (10..=11).contains(&digits_count) && !after_digit {
                candidates.push(RedactSpan {
                    start: m.start(),
                    end: m.end(),
                    priority: 6,
                    cat_key: "phone",
                    tag: "[SĐT]",
                });
            }
        }
    }
    if has("ip") {
        push_regex_spans(t, &RE_SENS_IP, 7, "ip", "[IP]", &mut candidates);
    }
    if has("passport") {
        push_regex_spans(
            t,
            &RE_SENS_PASSPORT,
            8,
            "passport",
            "[HỘ CHIẾU]",
            &mut candidates,
        );
    }
    if has("tax_id") {
        push_regex_spans(
            t,
            &RE_SENS_MST,
            9,
            "tax_id",
            "[MÃ SỐ THUẾ]",
            &mut candidates,
        );
    }
    if has("money") {
        push_regex_spans(t, &RE_SENS_MONEY, 10, "money", "[SỐ TIỀN]", &mut candidates);
    }

    if !keywords.is_empty() {
        let units = if diacritic_kw {
            Some(build_folded_units(t, false, true))
        } else {
            None
        };
        for kw in &keywords {
            if let Some(ref u) = units {
                let needle = fold_needle(kw, false, true);
                let nlen = needle.len();
                if nlen > 0 && u.len() >= nlen {
                    let mut i = 0usize;
                    while i + nlen <= u.len() {
                        if u[i..i + nlen]
                            .iter()
                            .zip(needle.iter())
                            .all(|(a, &b)| a.ch == b)
                        {
                            candidates.push(RedactSpan {
                                start: u[i].orig_start,
                                end: u[i + nlen - 1].orig_end,
                                priority: 11,
                                cat_key: "keyword",
                                tag: "[TỪ KHÓA]",
                            });
                            i += nlen;
                            continue;
                        }
                        i += 1;
                    }
                }
            } else {
                for (start, part) in t.match_indices(kw.as_str()) {
                    candidates.push(RedactSpan {
                        start,
                        end: start + part.len(),
                        priority: 11,
                        cat_key: "keyword",
                        tag: "[TỪ KHÓA]",
                    });
                }
            }
        }
    }

    // Select non-overlapping spans by priority (lowest prio number wins), then earliest start, longest span.
    candidates.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.start.cmp(&b.start))
            .then_with(|| b.end.cmp(&a.end))
    });
    let mut accepted: Vec<RedactSpan> = Vec::new();
    for cand in candidates {
        let overlaps = accepted
            .iter()
            .any(|s| cand.start < s.end && cand.end > s.start);
        if !overlaps {
            accepted.push(cand);
        }
    }
    accepted.sort_by_key(|s| s.start);

    let mut out = String::with_capacity(t.len());
    let mut last = 0usize;
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let total = accepted.len();
    for span in accepted {
        out.push_str(&t[last..span.start]);
        let masked = render_mask(
            &t[span.start..span.end],
            span.cat_key,
            span.tag,
            &mask_style,
        );
        out.push_str(&masked);
        *counts.entry(span.cat_key).or_default() += 1;
        last = span.end;
    }
    out.push_str(&t[last..]);

    let counts_json: Map<String, Value> = counts
        .into_iter()
        .map(|(k, v)| (k.to_owned(), json!(v)))
        .collect();
    json!({ "text": out, "redactions": total, "counts": counts_json })
}
