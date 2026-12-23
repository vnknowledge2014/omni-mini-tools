//! Markdown rendering, HTML -> Markdown, TOC generator (fence-aware + duplicate suffix), and Markdown formatter.

use crate::common::*;
use pulldown_cmark::{html, Options, Parser};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::LazyLock;

static RE_MD_SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+").expect("regex"));
static RE_MD_ITALIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|[^*])\*([^*\n]+)\*").expect("regex"));
static RE_HTML_TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").expect("regex"));
static RE_HEADINGS: LazyLock<[Regex; 6]> = LazyLock::new(|| {
    [
        Regex::new("<h1>(.*?)</h1>").expect("regex"),
        Regex::new("<h2>(.*?)</h2>").expect("regex"),
        Regex::new("<h3>(.*?)</h3>").expect("regex"),
        Regex::new("<h4>(.*?)</h4>").expect("regex"),
        Regex::new("<h5>(.*?)</h5>").expect("regex"),
        Regex::new("<h6>(.*?)</h6>").expect("regex"),
    ]
});
static RE_HTML2MD_H1: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(.+)\n=+$").expect("regex"));
static RE_HTML2MD_H2: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(.+)\n-+$").expect("regex"));
static RE_HTML2MD_SEP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\|(?:---\|)+").expect("regex"));

fn anchor_slug(title: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in title.to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
            dash = false;
        } else if (c.is_whitespace() || c == '-') && !out.is_empty() && !dash {
            out.push('-');
            dash = true;
        }
    }
    out.trim_matches('-').to_owned()
}

pub(super) fn render_markdown(text: &str) -> String {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_FOOTNOTES);
    let parser = Parser::new_ext(text, opts);
    let mut out = String::new();
    html::push_html(&mut out, parser);
    let mut builder = ammonia::Builder::default();
    builder.link_rel(None);
    for tag in ["h1", "h2", "h3", "h4", "h5", "h6"] {
        builder.add_tag_attributes(tag, &["id"]);
    }
    builder.add_tag_attributes("code", &["class"]);
    let mut clean = builder.clean(&out).to_string();
    let tags = &*RE_HTML_TAGS;
    for (idx, re) in RE_HEADINGS.iter().enumerate() {
        let n = idx + 1;
        clean = re
            .replace_all(&clean, |c: &regex::Captures| {
                let inner = &c[1];
                let plain = tags.replace_all(inner, "");
                format!("<h{n} id=\"{}\">{inner}</h{n}>", anchor_slug(&plain))
            })
            .into_owned();
    }
    clean.trim_end().to_owned()
}

fn format_markdown_text(text: &str) -> String {
    if text.trim().is_empty() {
        return String::new();
    }
    let space_re = &*RE_MD_SPACE;
    let italic_re = &*RE_MD_ITALIC;
    let mut lines: Vec<String> = Vec::new();
    let mut in_fence = false;
    let mut blank = 0;

    for raw in text.lines() {
        let line = raw.trim_end();
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if !in_fence {
            // Preserve leading list indentation while collapsing inline multi-spaces!
            let leading_ws_len = line.len() - line.trim_start_matches(' ').len();
            let body = &line[leading_ws_len..];
            let collapsed = space_re.replace_all(body, " ").trim_end().to_owned();
            let formatted_body = italic_re.replace_all(&collapsed, "${1}_${2}_").into_owned();
            let formatted = if formatted_body.is_empty() {
                String::new()
            } else {
                format!("{}{}", " ".repeat(leading_ws_len), formatted_body)
            };
            if formatted.trim().is_empty() {
                blank += 1;
                if blank > 1 {
                    continue;
                }
                lines.push(String::new());
            } else {
                blank = 0;
                lines.push(formatted);
            }
        } else {
            blank = 0;
            lines.push(line.to_owned());
        }
    }

    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].starts_with('|') {
            let mut rows: Vec<Vec<String>> = Vec::new();
            while i < lines.len() && lines[i].starts_with('|') {
                let cells: Vec<String> = lines[i]
                    .trim_matches('|')
                    .split('|')
                    .map(|c| c.trim().to_owned())
                    .collect();
                rows.push(cells);
                i += 1;
            }
            let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
            let mut widths = vec![3usize; cols];
            for row in &rows {
                for (j, cell) in row.iter().enumerate() {
                    widths[j] = widths[j].max(cell.chars().count());
                }
            }
            for row in rows {
                let cells: Vec<String> = (0..cols)
                    .map(|j| {
                        let cell = row.get(j).map_or("", String::as_str);
                        format!("{cell:<width$}", width = widths[j])
                    })
                    .collect();
                out.push(format!("| {} |", cells.join(" | ")));
            }
            continue;
        }
        let line = &lines[i];
        if line.starts_with("- ")
            && out
                .last()
                .is_some_and(|prev: &String| !prev.is_empty() && !prev.starts_with("- "))
        {
            out.push(String::new());
        }
        out.push(line.clone());
        i += 1;
    }
    format!("{}\n", out.join("\n").trim_end())
}

pub(super) fn markdown_tool(slug: &str, input: &Value, t: &str) -> Value {
    match slug {
        "soan-thao-markdown" => json!({"text": t, "markdown": t, "html": render_markdown(t)}),
        "xem-truoc-markdown" | "markdown-sang-html" => {
            let html_body = render_markdown(t);
            if bool_or(input, "full_document", false) {
                let title = html_escape(str_field(input, &["title"]).unwrap_or("Document"));
                let full = format!(
                    "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n<style>body{{font-family:system-ui,sans-serif;max-width:760px;margin:2rem auto;padding:0 1rem;line-height:1.6}}</style>\n</head>\n<body>\n{html_body}\n</body>\n</html>\n"
                );
                json!({"html": full})
            } else {
                json!({"html": html_body})
            }
        }
        "html-sang-markdown" => {
            let mut md = html2md::parse_html(t);
            md = RE_HTML2MD_H1.replace_all(&md, "# $1").into_owned();
            md = RE_HTML2MD_H2.replace_all(&md, "## $1").into_owned();
            md = md
                .lines()
                .map(|l| {
                    l.strip_prefix("* ")
                        .map_or_else(|| l.to_owned(), |rest| format!("-   {rest}"))
                })
                .collect::<Vec<_>>()
                .join("\n");
            md = RE_HTML2MD_SEP
                .replace_all(&md, |c: &regex::Captures| {
                    let n = c[0].matches("---").count();
                    format!("| {} |", vec!["---"; n].join(" | "))
                })
                .into_owned();
            json!({"text": md.trim().to_owned()})
        }
        "tao-muc-luc-markdown" => {
            let min_level = u64_or(input, "min_level", 2).clamp(1, 6) as usize;
            let max_level = u64_or(input, "max_level", 6).clamp(min_level as u64, 6) as usize;
            let numbered = bool_or(input, "numbered", false);
            let mut toc = String::new();
            let mut in_fence = false;
            let mut slug_counts: HashMap<String, usize> = HashMap::new();
            let mut item_idx = 0usize;

            for line in t.lines() {
                if line.trim_start().starts_with("```") {
                    in_fence = !in_fence;
                    continue;
                }
                if in_fence {
                    continue;
                }
                let hashes = line.chars().take_while(|c| *c == '#').count();
                if (min_level..=max_level).contains(&hashes)
                    && line.chars().nth(hashes).is_some_and(char::is_whitespace)
                {
                    let title = line[hashes..].trim();
                    if !title.is_empty() {
                        let base_slug = anchor_slug(title);
                        let seen_n = slug_counts.entry(base_slug.clone()).or_insert(0);
                        let final_slug = if *seen_n == 0 {
                            base_slug
                        } else {
                            format!("{base_slug}-{seen_n}")
                        };
                        *seen_n += 1;
                        item_idx += 1;
                        let marker = if numbered {
                            format!("{item_idx}.")
                        } else {
                            "-".to_owned()
                        };
                        toc.push_str(&format!(
                            "{}{} [{}](#{})\n",
                            "  ".repeat(hashes - min_level),
                            marker,
                            title,
                            final_slug
                        ));
                    }
                }
            }
            json!({"text": toc.trim_end().to_owned()})
        }
        _ => json!({"text": format_markdown_text(t)}),
    }
}
