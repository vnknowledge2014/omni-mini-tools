//! Text statistics, 2026 social platform limits, repeat detection, and text/Markdown/unified diffs.

use crate::common::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use similar::{ChangeTag, TextDiff};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

static RE_URL_X: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://[^\s<>"']+"#).expect("regex"));
static RE_MD_SYNTAX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^#{1,6}\s+|^>\s+|^[-*+]\s+|^\d+\.\s+|[*_`~]").expect("regex")
});

fn split_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        cur.push(c);
        if matches!(c, '.' | '!' | '?' | '…') {
            let t = cur.trim();
            if !t.is_empty() {
                out.push(t.to_owned());
            }
            cur.clear();
        }
    }
    let t = cur.trim();
    if !t.is_empty() {
        out.push(t.to_owned());
    }
    out
}

fn stat_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|w| w.chars().any(|c| c.is_alphabetic()))
        .count()
}

fn stat_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        if matches!(c, '.' | '!' | '?' | '…' | '\n') {
            let t = cur.trim();
            if !t.is_empty() {
                out.push(t.to_owned());
            }
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    let t = cur.trim();
    if !t.is_empty() {
        out.push(t.to_owned());
    }
    out
}

fn paragraphs(text: &str) -> Vec<String> {
    text.split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn top_words(text: &str, limit: usize, filter_stopwords: bool) -> Vec<(String, usize)> {
    const STOPWORDS: &[&str] = &[
        "và", "của", "là", "có", "trong", "cho", "với", "các", "những", "một", "để", "này", "đã",
        "the", "and", "is", "in", "to", "of", "a", "for", "with", "on", "that", "this", "it",
    ];
    let mut counts: HashMap<String, usize> = HashMap::new();
    for w in text.split_whitespace() {
        let norm: String = w
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '\'' || *c == '-')
            .collect::<String>()
            .to_lowercase();
        if !norm.is_empty() && (!filter_stopwords || !STOPWORDS.contains(&norm.as_str())) {
            *counts.entry(norm).or_default() += 1;
        }
    }
    let mut v: Vec<_> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(limit);
    v
}

/// X/Twitter weighted length: every URL counts as 23 chars; CJK/emoji weight 2; Latin/VN weight 1.
pub(super) fn x_weighted_len(text: &str) -> usize {
    let mut url_count = 0usize;
    for _m in RE_URL_X.find_iter(text) {
        url_count += 1;
    }
    let non_url_text = RE_URL_X.replace_all(text, "");
    let mut extra = 0usize;
    for g in non_url_text.graphemes(true) {
        if g.chars().any(|c| {
            let u = c as u32;
            u >= 0x1F000
                || (0x4E00..=0x9FFF).contains(&u)
                || (0x3040..=0x30FF).contains(&u)
                || (0xAC00..=0xD7AF).contains(&u)
        }) {
            extra += 1;
        }
    }
    non_url_text.graphemes(true).count() + extra + url_count * 23
}

fn is_gsm7(text: &str) -> bool {
    text.chars().all(|c| {
        c.is_ascii() && !matches!(c, '`' | '~' | '[' | ']' | '{' | '}' | '\\' | '^' | '|')
            || matches!(c, '€')
    })
}

fn social_platform_limits(text: &str, chars: usize) -> Value {
    let x_len = x_weighted_len(text);
    let gsm = is_gsm7(text);
    let sms_limit = if gsm { 160 } else { 70 };
    let sms_multi = if gsm { 153 } else { 67 };
    let sms_segments = if chars == 0 {
        0
    } else if chars <= sms_limit {
        1
    } else {
        chars.div_ceil(sms_multi)
    };

    let platforms = [
        ("x", "X (Twitter)", 280usize, x_len),
        ("threads", "Threads", 500, chars),
        ("bluesky", "Bluesky", 300, chars),
        ("instagram_caption", "Instagram Caption", 2200, chars),
        ("instagram_bio", "Instagram Bio", 150, chars),
        ("facebook_post", "Facebook Post", 63206, chars),
        ("tiktok_caption", "TikTok Caption", 4000, chars),
        ("youtube_title", "YouTube Title", 100, chars),
        ("youtube_description", "YouTube Description", 5000, chars),
        ("linkedin_post", "LinkedIn Post", 3000, chars),
        ("zalo", "Zalo Post / Tin nhắn", 3000, chars),
        ("seo_title", "SEO Meta Title", 60, chars),
        ("seo_description", "SEO Meta Description", 160, chars),
    ];

    let mut map = Map::new();
    for (id, label, limit, count) in platforms {
        map.insert(
            id.to_owned(),
            json!({
                "label": label,
                "count": count,
                "limit": limit,
                "remaining": (limit as isize) - (count as isize),
                "within_limit": count <= limit,
                "percent": (count as f64 / limit as f64 * 100.0).min(999.9)
            }),
        );
    }
    map.insert(
        "sms".to_owned(),
        json!({
            "label": if gsm { "SMS (GSM-7)" } else { "SMS (UCS-2 Unicode)" },
            "count": chars,
            "limit": sms_limit,
            "encoding": if gsm { "GSM-7" } else { "UCS-2" },
            "segments": sms_segments,
            "within_limit": chars <= sms_limit
        }),
    );
    Value::Object(map)
}

pub(super) fn stats_tool(slug: &str, input: &Value, t: &str) -> Value {
    match slug {
        "word-counter" => {
            let wc = words(t).len();
            let chars = t.chars().count();
            let no_space = t.chars().filter(|c| !c.is_whitespace()).count();
            let sents = split_sentences(t).len();
            let paras = paragraphs(t).len();
            let minutes = (wc as f64 / 200.0).ceil() as u64;
            json!({
                "words": wc,
                "characters": chars,
                "characters_no_spaces": no_space,
                "sentences": sents,
                "paragraphs": paras,
                "reading_minutes": minutes,
                "top_words": top_words(t, 10, false)
                    .into_iter()
                    .map(|(w, n)| json!({"word": w, "count": n}))
                    .collect::<Vec<_>>()
            })
        }
        "character-counter" | "social-character-counter" => {
            let chars = t.graphemes(true).count();
            let letters = t.chars().filter(|c| c.is_alphabetic()).count();
            let digits = t.chars().filter(|c| c.is_numeric()).count();
            let punctuation = t
                .chars()
                .filter(|c| {
                    matches!(
                        get_general_category(*c),
                        GeneralCategory::ConnectorPunctuation
                            | GeneralCategory::DashPunctuation
                            | GeneralCategory::ClosePunctuation
                            | GeneralCategory::FinalPunctuation
                            | GeneralCategory::InitialPunctuation
                            | GeneralCategory::OtherPunctuation
                            | GeneralCategory::OpenPunctuation
                    )
                })
                .count();
            let emoji = t
                .graphemes(true)
                .filter(|g| g.chars().any(|c| (c as u32) >= 0x1F300))
                .count();
            let no_space = t.graphemes(true).filter(|g| !g.trim().is_empty()).count();
            let mut out = json!({
                "characters": chars,
                "graphemes": chars,
                "letters": letters,
                "digits": digits,
                "punctuation": punctuation,
                "emoji": emoji,
                "bytes": t.len(),
                "non_space": no_space,
                "words": stat_words(t),
                "platform": input.get("platform")
            });
            if slug == "social-character-counter" {
                let platforms = social_platform_limits(t, chars);
                if let Some(p_key) = str_field(input, &["platform"]).map(str::to_ascii_lowercase) {
                    if let Some(sel) = platforms.get(&p_key) {
                        out["selected_platform"] = sel.clone();
                    }
                }
                out["platforms"] = platforms;
                out["x_weighted"] = json!(x_weighted_len(t));
            }
            out
        }
        "line-counter" => {
            let lines: Vec<&str> = t.lines().collect();
            let non_empty = lines.iter().filter(|l| !l.trim().is_empty()).count();
            let longest = lines
                .iter()
                .map(|l| l.graphemes(true).count())
                .max()
                .unwrap_or(0);
            let total: usize = lines
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.graphemes(true).count())
                .sum();
            json!({
                "lines": lines.len(),
                "non_empty_lines": non_empty,
                "empty_lines": lines.len().saturating_sub(non_empty),
                "longest_line": longest,
                "avg_line": if non_empty == 0 { 0.0 } else { total as f64 / non_empty as f64 },
                "words": stat_words(t)
            })
        }
        "paragraph-counter" => {
            let paras = paragraphs(t);
            let wc = stat_words(t);
            let per_paragraph: Vec<Value> = paras
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    json!({
                        "index": i + 1,
                        "words": stat_words(p),
                        "characters": p.graphemes(true).count(),
                        "sentences": stat_sentences(p).len()
                    })
                })
                .collect();
            json!({
                "paragraphs": paras.len(),
                "sentences": stat_sentences(t).len(),
                "words": wc,
                "avg_words": if paras.is_empty() { 0.0 } else { wc as f64 / paras.len() as f64 },
                "per_paragraph": per_paragraph
            })
        }
        "sentence-counter" => {
            let sents = stat_sentences(t);
            let threshold = u64_or(input, "threshold", 25) as usize;
            let counts: Vec<usize> = sents.iter().map(|s| stat_words(s)).collect();
            let total: usize = counts.iter().sum();
            let flagged: Vec<Value> = sents
                .iter()
                .zip(counts.iter())
                .enumerate()
                .filter(|(_, (_, c))| **c > threshold)
                .map(|(i, (s, c))| json!({"index": i + 1, "words": c, "sentence": s}))
                .collect();
            json!({
                "sentences": sents.len(),
                "avg_words": if sents.is_empty() { 0.0 } else { total as f64 / sents.len() as f64 },
                "longest_words": counts.iter().copied().max().unwrap_or(0),
                "over_threshold": flagged.len(),
                "flagged": flagged
            })
        }
        "reading-time-estimator" => {
            let wc = stat_words(t);
            let wpm_read = f64_or(input, "wpm", 200.0).clamp(50.0, 1000.0);
            let wpm_speak = f64_or(input, "speaking_wpm", 150.0).clamp(50.0, 500.0);
            json!({
                "words": wc,
                "paragraphs": paragraphs(t).len(),
                "wpm": wpm_read,
                "minutes": (wc as f64 / wpm_read).ceil(),
                "seconds": (wc as f64 / wpm_read * 60.0).ceil(),
                "reading_seconds": if wc == 0 { 0.0 } else { (wc as f64 / wpm_read * 60.0).floor().max(1.0) },
                "speaking_seconds": (wc as f64 / wpm_speak * 60.0).round()
            })
        }
        "text-analyzer" => {
            let wc = stat_words(t);
            let filter_sw = bool_or(input, "exclude_stopwords", false);
            let unique = top_words(t, usize::MAX, filter_sw).len();
            json!({
                "words": wc,
                "unique_words": unique,
                "characters": t.graphemes(true).count(),
                "sentences": stat_sentences(t).len(),
                "paragraphs": paragraphs(t).len(),
                "reading_seconds": if wc == 0 { 0.0 } else { (wc as f64 / 200.0 * 60.0).floor().max(1.0) },
                "lexical_diversity": if wc == 0 { 0.0 } else { unique as f64 / wc as f64 },
                "avg_word_length": if wc == 0 { 0.0 } else { t.split_whitespace().map(|w| w.chars().count()).sum::<usize>() as f64 / wc as f64 },
                "top_words": top_words(t, 15, filter_sw)
                    .into_iter()
                    .map(|(w, n)| json!({"word": w, "count": n}))
                    .collect::<Vec<_>>()
            })
        }
        "find-duplicate-words" => {
            let all = top_words(t, usize::MAX, false);
            let dups: Vec<_> = all.iter().filter(|(_, n)| *n > 1).cloned().collect();
            let norm: Vec<String> = t
                .split_whitespace()
                .map(|w| {
                    w.chars()
                        .filter(|c| c.is_alphanumeric())
                        .collect::<String>()
                        .to_lowercase()
                })
                .filter(|w| !w.is_empty())
                .collect();
            let adjacent_pairs: Vec<Value> = norm
                .windows(2)
                .enumerate()
                .filter(|(_, w)| w[0] == w[1])
                .map(|(i, w)| json!({"index": i, "word": w[0]}))
                .collect();
            json!({
                "duplicates": dups.into_iter().map(|(w, n)| json!({"word": w, "count": n})).collect::<Vec<_>>(),
                "adjacent_repeats": adjacent_pairs.len(),
                "adjacent_list": adjacent_pairs,
                "repeated_words": all.iter().filter(|(_, n)| *n > 1).count(),
                "total_words": stat_words(t),
                "unique_words": all.len()
            })
        }
        _ => {
            // find-repeated-phrases
            let min_n = (u64_or(input, "min_words", 2) as usize).clamp(2, 10);
            let max_n = (u64_or(input, "max_words", 10) as usize).clamp(min_n, 15);
            let min_count = u64_or(input, "min_count", 2).max(2) as usize;
            let ws: Vec<String> = t.split_whitespace().map(|w| w.to_lowercase()).collect();
            let mut counts: HashMap<String, usize> = HashMap::new();
            for n in min_n..=max_n {
                for w in ws.windows(n) {
                    *counts.entry(w.join(" ")).or_default() += 1;
                }
            }
            let repeated: Vec<(String, usize)> = counts
                .into_iter()
                .filter(|(_, n)| *n >= min_count)
                .collect();
            let mut by_count: HashMap<usize, Vec<Vec<&str>>> = HashMap::new();
            for (p, n) in &repeated {
                by_count
                    .entry(*n)
                    .or_default()
                    .push(p.split_whitespace().collect());
            }
            let mut v: Vec<(String, usize)> = repeated
                .iter()
                .filter(|(p, n)| {
                    let pw: Vec<&str> = p.split_whitespace().collect();
                    let same_count = by_count.get(n).map_or(&[][..], Vec::as_slice);
                    !same_count.iter().any(|qw| {
                        qw.len() > pw.len() && qw.windows(pw.len()).any(|w| w == pw.as_slice())
                    })
                })
                .map(|(p, n)| (p.clone(), *n))
                .collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            json!({
                "phrases": v.into_iter().take(50).map(|(p, n)| json!({"phrase": p, "count": n})).collect::<Vec<_>>()
            })
        }
    }
}

fn strip_md_markers(s: &str) -> String {
    RE_MD_SYNTAX.replace_all(s, "").into_owned()
}

pub(super) fn diff_tool(slug: &str, input: &Value) -> Value {
    let raw_left = str_field(input, &["left", "a", "text1", "text"]).unwrap_or("");
    let raw_right = str_field(input, &["right", "b", "text2"]).unwrap_or("");
    let nfc_norm = bool_or(input, "nfc", false);
    let ignore_case = bool_or(input, "ignore_case", false);
    let ignore_ws = bool_or(input, "ignore_whitespace", false);
    let mode = str_field(input, &["mode", "granularity"])
        .unwrap_or("")
        .to_ascii_lowercase();

    let normalize = |s: &str| -> String {
        let mut out = if nfc_norm {
            s.nfc().collect()
        } else {
            s.to_owned()
        };
        if slug == "compare-markdown" && mode == "content" {
            out = strip_md_markers(&out);
        }
        if ignore_case {
            out = out.to_lowercase();
        }
        if ignore_ws {
            out = out
                .lines()
                .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join("\n");
        }
        out
    };

    let left = normalize(raw_left);
    let right = normalize(raw_right);

    let diff = TextDiff::from_lines(&left, &right);
    let mut unified = String::new();
    let mut patch = String::new();
    if slug == "text-diff" {
        let file_a = str_field(input, &["file_a", "label_a"]).unwrap_or("a/text.txt");
        let file_b = str_field(input, &["file_b", "label_b"]).unwrap_or("b/text.txt");
        patch = diff
            .unified_diff()
            .context_radius(3)
            .header(file_a, file_b)
            .to_string();
    }

    let mut changes = 0;
    for group in diff.grouped_ops(3) {
        for op in group {
            for change in diff.iter_changes(&op) {
                let sign = match change.tag() {
                    ChangeTag::Delete => {
                        changes += 1;
                        "-"
                    }
                    ChangeTag::Insert => {
                        changes += 1;
                        "+"
                    }
                    ChangeTag::Equal => " ",
                };
                unified.push_str(sign);
                unified.push_str(change.value());
                if !change.value().ends_with('\n') {
                    unified.push('\n');
                }
            }
        }
    }

    let left_lines: Vec<&str> = left.lines().collect();
    let right_lines: Vec<&str> = right.lines().collect();
    let line_diff = TextDiff::from_slices(&left_lines, &right_lines);
    let (mut added, mut deleted, mut equal_lines) = (0usize, 0usize, 0usize);
    for change in line_diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Insert => added += 1,
            ChangeTag::Delete => deleted += 1,
            ChangeTag::Equal => equal_lines += 1,
        }
    }
    let total = left_lines.len().max(right_lines.len());
    let similarity = if total == 0 {
        100.0
    } else {
        equal_lines as f64 / total as f64 * 100.0
    };

    let mut out = json!({
        "diff": if slug == "text-diff" && !patch.is_empty() { patch.clone() } else { unified },
        "changed_lines": changes,
        "added_lines": added,
        "deleted_lines": deleted,
        "similarity": similarity,
        "equal": changes == 0
    });

    if slug == "text-diff" {
        out["patch"] = json!(patch);
        if mode == "word" || mode == "words" {
            let wdiff = TextDiff::from_words(&left, &right);
            let segs: Vec<Value> = wdiff
                .iter_all_changes()
                .map(|c| {
                    json!({
                        "op": match c.tag() {
                            ChangeTag::Insert => "insert",
                            ChangeTag::Delete => "delete",
                            ChangeTag::Equal => "equal",
                        },
                        "value": c.value()
                    })
                })
                .collect();
            out["word_diff"] = json!(segs);
        } else if mode == "char" || mode == "chars" {
            let cdiff = TextDiff::from_chars(&left, &right);
            let segs: Vec<Value> = cdiff
                .iter_all_changes()
                .map(|c| {
                    json!({
                        "op": match c.tag() {
                            ChangeTag::Insert => "insert",
                            ChangeTag::Delete => "delete",
                            ChangeTag::Equal => "equal",
                        },
                        "value": c.value()
                    })
                })
                .collect();
            out["char_diff"] = json!(segs);
        }
    } else if slug == "compare-markdown" {
        let pl = strip_md_markers(raw_left);
        let pr = strip_md_markers(raw_right);
        let pdiff = TextDiff::from_lines(&pl, &pr);
        let mut p_out = String::new();
        for ch in pdiff.iter_all_changes() {
            let sign = match ch.tag() {
                ChangeTag::Delete => "-",
                ChangeTag::Insert => "+",
                ChangeTag::Equal => " ",
            };
            p_out.push_str(sign);
            p_out.push_str(ch.value());
            if !ch.value().ends_with('\n') {
                p_out.push('\n');
            }
        }
        out["plain_diff"] = json!(p_out);
        out["plain_equal"] = json!(pl == pr);
    }

    // Deduplicate unused warning if HashSet wasn't needed
    let _ = HashSet::<usize>::new();
    out
}
