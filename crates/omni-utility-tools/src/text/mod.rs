//! Text tools module (89 tools): stats, case/styles, line transforms, extractors, markdown, codecs, social/URL/Unicode, replace/crypto.

mod case_style;
mod codecs;
mod lines_extract;
mod markdown;
mod replace_crypto;
mod social_url_unicode;
mod stats_diff;

use crate::common::*;
use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::{json, Value};

pub use case_style::fold_case;

pub const SLUGS: &[&str] = &[
    "word-counter",
    "case-converter",
    "fancy-text-generator",
    "bold-unicode-text",
    "italic-unicode-text",
    "script-unicode-text",
    "bubble-unicode-text",
    "small-caps-text",
    "strikethrough-text",
    "upside-down-text",
    "plain-text-normalizer",
    "deduplicate-lines",
    "remove-blank-lines",
    "collapse-whitespace",
    "trim-whitespace",
    "reverse-lines",
    "shuffle-lines",
    "sort-lines",
    "number-lines",
    "smart-quotes",
    "strip-html-tags",
    "clean-text",
    "extract-emails",
    "extract-urls",
    "extract-phone-numbers",
    "extract-hashtags",
    "extract-mentions",
    "extract-numbers",
    "extract-markdown-links",
    "character-counter",
    "line-counter",
    "paragraph-counter",
    "sentence-counter",
    "reading-time-estimator",
    "text-analyzer",
    "find-duplicate-words",
    "find-repeated-phrases",
    "compare-text",
    "compare-markdown",
    "text-diff",
    "markdown-editor",
    "markdown-preview",
    "markdown-to-html",
    "html-to-markdown",
    "markdown-toc-generator",
    "format-markdown",
    "encrypt-text",
    "decrypt-text",
    "find-and-replace",
    "redact-sensitive-data",
    "unicode-inspector",
    "show-whitespace",
    "clean-url",
    "utm-link-builder",
    "lorem-ipsum-generator",
    "social-character-counter",
    "caption-formatter",
    "hashtag-generator",
    "instagram-line-breaks",
    "thread-splitter",
    "to-uppercase",
    "to-lowercase",
    "to-sentence-case",
    "to-title-case",
    "to-camel-case",
    "to-pascal-case",
    "to-snake-case",
    "to-constant-case",
    "to-kebab-case",
    "to-dot-case",
    "to-path-case",
    "url-slug-generator",
    "base64-encode",
    "base64-decode",
    "base32-encode",
    "text-to-hex",
    "hex-to-text",
    "text-binary-converter",
    "text-octal-converter",
    "ascii-converter",
    "unicode-codepoint-converter",
    "unicode-escape",
    "url-encode",
    "url-decode",
    "html-entity-encode",
    "html-entity-decode",
    "rot13-cipher",
    "morse-code",
    "regex-escape",
];

pub fn slug(text: &str) -> String {
    case_style::slugify(text, "-")
}

pub fn run(slug_str: &str, input: &Value, _opts: &ExecuteOptions) -> Result<ToolOutput> {
    if let Some((op, dir)) = codecs::codec_spec(slug_str) {
        return codecs::codec(op, dir, input);
    }

    match slug_str {
        "compare-text" | "compare-markdown" | "text-diff" => {
            return Ok(ToolOutput::json(stats_diff::diff_tool(slug_str, input)));
        }
        "clean-url" => return Ok(ToolOutput::json(social_url_unicode::clean_link(input)?)),
        "utm-link-builder" => {
            return Ok(ToolOutput::json(social_url_unicode::build_utm_link(input)?))
        }
        "lorem-ipsum-generator" => {
            return Ok(ToolOutput::json(social_url_unicode::lorem_tool(input)))
        }
        _ => {}
    }

    let t = text(input)?;
    let val = match slug_str {
        "word-counter"
        | "character-counter"
        | "social-character-counter"
        | "line-counter"
        | "paragraph-counter"
        | "sentence-counter"
        | "reading-time-estimator"
        | "text-analyzer"
        | "find-duplicate-words"
        | "find-repeated-phrases" => stats_diff::stats_tool(slug_str, input, &t),

        "case-converter" | "to-uppercase" | "to-lowercase" | "to-sentence-case"
        | "to-title-case" | "to-camel-case" | "to-pascal-case" | "to-snake-case"
        | "to-constant-case" | "to-kebab-case" | "to-dot-case" | "to-path-case" => {
            let kind = match slug_str {
                "to-sentence-case" => "sentence",
                "case-converter" => {
                    str_field(input, &["op", "mode", "kind", "calc", "style"]).unwrap_or("sentence")
                }
                "to-uppercase" => "upper",
                "to-lowercase" => "lower",
                "to-title-case" => "title",
                "to-camel-case" => "camel",
                "to-pascal-case" => "pascal",
                "to-snake-case" => "snake",
                "to-constant-case" => "constant",
                "to-kebab-case" => "kebab",
                "to-dot-case" => "dot",
                "to-path-case" => "path",
                _ => "sentence",
            };
            json!({ "text": case_style::convert_case(&t, kind) })
        }

        "url-slug-generator" => {
            let sep = str_field(input, &["sep"]).unwrap_or("-");
            let mut s = case_style::slugify(&t, sep);
            let max = u64_or(input, "max", 0) as usize;
            if max > 0 && s.chars().count() > max {
                s = s.chars().take(max).collect();
            }
            json!({ "text": s })
        }

        "fancy-text-generator"
        | "bold-unicode-text"
        | "italic-unicode-text"
        | "script-unicode-text"
        | "bubble-unicode-text"
        | "small-caps-text"
        | "strikethrough-text"
        | "upside-down-text" => case_style::fancy_text_tool(slug_str, input, &t),

        "plain-text-normalizer" => json!({ "text": case_style::unstyle(&t) }),

        "smart-quotes" => {
            let style = str_field(input, &["style"]).unwrap_or("en");
            let reverse = bool_or(input, "reverse", false);
            json!({ "text": case_style::smart_quotes_opts(&t, style, reverse) })
        }

        "deduplicate-lines"
        | "remove-blank-lines"
        | "collapse-whitespace"
        | "trim-whitespace"
        | "reverse-lines"
        | "shuffle-lines"
        | "sort-lines"
        | "number-lines"
        | "strip-html-tags"
        | "clean-text" => lines_extract::line_transform(slug_str, input, &t),

        "extract-emails"
        | "extract-urls"
        | "extract-phone-numbers"
        | "extract-hashtags"
        | "extract-mentions"
        | "extract-numbers"
        | "extract-markdown-links" => lines_extract::extract_tool(slug_str, input, &t),

        "markdown-editor"
        | "markdown-preview"
        | "markdown-to-html"
        | "html-to-markdown"
        | "markdown-toc-generator"
        | "format-markdown" => markdown::markdown_tool(slug_str, input, &t),

        "encrypt-text" | "decrypt-text" => {
            return replace_crypto::crypto_tool(slug_str, input, &t);
        }

        "find-and-replace" => replace_crypto::replace_tool(input, &t)?,

        "redact-sensitive-data" => replace_crypto::redact_tool(input, &t),

        "unicode-inspector" => social_url_unicode::inspect_unicode(&t),
        "show-whitespace" => social_url_unicode::show_whitespace(&t),

        "instagram-line-breaks" | "caption-formatter" | "hashtag-generator" | "thread-splitter" => {
            social_url_unicode::social_tool(slug_str, input, &t)
        }

        _ => {
            return Err(ToolError::new(
                ErrorCode::NotFound,
                format!("text handler does not support `{slug_str}`"),
            ));
        }
    };

    Ok(ToolOutput::json(val))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn norm_html(s: &str) -> String {
        static RE_BLANK: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r#"\s+target="_blank""#).expect("re"));
        static RE_REL: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r#"\s+rel="[^"]*""#).expect("re"));
        static RE_GAP: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r">\s+<").expect("re"));
        let a = RE_BLANK.replace_all(s, "");
        let b = RE_REL.replace_all(&a, "");
        let c = RE_GAP.replace_all(&b, "><");
        c.trim().to_owned()
    }

    fn extract_out(slug: &str, data: &Value) -> String {
        if slug == "markdown-editor" {
            if let Some(s) = data.get("html").and_then(Value::as_str) {
                return s.to_owned();
            }
            if let Some(s) = data.get("text").and_then(Value::as_str) {
                return s.to_owned();
            }
        }
        if let Some(s) = data.get("text").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(s) = data.get("html").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(s) = data.get("result").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(arr) = data.get("items").and_then(Value::as_array) {
            return arr
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n");
        }
        serde_json::to_string(data).unwrap_or_default()
    }

    #[test]
    fn text_transform_codec_extract_and_markdown_contracts() {
        let opts = ExecuteOptions::default();

        let upper = run("to-uppercase", &json!({ "text": "xin chào" }), &opts).unwrap();
        assert_eq!(extract_out("to-uppercase", &upper.result), "XIN CHÀO");

        let slug = run(
            "url-slug-generator",
            &json!({ "text": "Omni Utility 2026!" }),
            &opts,
        )
        .unwrap();
        assert_eq!(
            extract_out("url-slug-generator", &slug.result),
            "omni-utility-2026"
        );

        let b64 = run(
            "base64-encode",
            &json!({ "text": "Infinite Agent Labs" }),
            &opts,
        )
        .unwrap();
        let b64_s = extract_out("base64-encode", &b64.result);
        let dec = run("base64-decode", &json!({ "text": b64_s }), &opts).unwrap();
        assert_eq!(
            extract_out("base64-decode", &dec.result),
            "Infinite Agent Labs"
        );

        let emails = run(
            "extract-emails",
            &json!({ "text": "Contact user@example.com or help@example.org" }),
            &opts,
        )
        .unwrap();
        let email_out = extract_out("extract-emails", &emails.result);
        assert!(email_out.contains("user@example.com") && email_out.contains("help@example.org"));

        let md = run(
            "markdown-to-html",
            &json!({ "text": "# Hello\n\nOmni **Utility**" }),
            &opts,
        )
        .unwrap();
        let html = norm_html(&extract_out("markdown-to-html", &md.result));
        assert!(
            html.contains("<h1 id=\"hello\">Hello</h1>")
                && html.contains("<strong>Utility</strong>")
        );
    }

    #[test]
    fn text_upgrades_crypto_vi_sort_phones_ig_unicode_html5_redact() {
        let opts = ExecuteOptions::default();

        // Text encrypt/decrypt OMNIU1. + reject empty password
        assert!(run(
            "encrypt-text",
            &json!({"text": "secret", "password": ""}),
            &opts
        )
        .is_err());
        let enc = run(
            "encrypt-text",
            &json!({"text": "Xin chào!", "password": "pw"}),
            &opts,
        )
        .unwrap();
        let tok = enc.result["text"].as_str().unwrap();
        assert!(tok.starts_with("OMNIU1."));
        let dec = run(
            "decrypt-text",
            &json!({"text": tok, "password": "pw"}),
            &opts,
        )
        .unwrap();
        assert_eq!(dec.result["text"], "Xin chào!");

        // Vietnamese collation
        let sorted = run(
            "sort-lines",
            &json!({"text": "đà\năn\nâm\nao\nbò\ndê"}),
            &opts,
        )
        .unwrap();
        assert_eq!(sorted.result["text"], "ao\năn\nâm\nbò\ndê\nđà");

        // Instagram U+2800 & thread URL rule
        let ig = run("instagram-line-breaks", &json!({"text": "A\n\nB"}), &opts).unwrap();
        assert_eq!(ig.result["text"], "A\n\u{2800}\nB");

        // Surrogate decode & ROT47 & HTML5 entities
        let uni = run(
            "unicode-escape",
            &json!({"text": r"\uD83D\uDE00\u{1F680}", "decode": true}),
            &opts,
        )
        .unwrap();
        assert_eq!(uni.result["result"], "😀🚀");
        let r47 = run(
            "rot13-cipher",
            &json!({"text": "Hello!", "mode": "rot47"}),
            &opts,
        )
        .unwrap();
        let r47_back = run(
            "rot13-cipher",
            &json!({"text": r47.result["result"], "mode": "rot47"}),
            &opts,
        )
        .unwrap();
        assert_eq!(r47_back.result["result"], "Hello!");
        let html_e = run(
            "html-entity-decode",
            &json!({"text": "&euro; &mdash; &agrave;"}),
            &opts,
        )
        .unwrap();
        assert_eq!(html_e.result["result"], "€ — à");

        // Diacritic-insensitive find/replace + Luhn PII redaction
        let rep = run("find-and-replace", &json!({"text": "Hà Nội và Ha Noi", "find": "ha noi", "replace": "HN", "diacritic_insensitive": true, "case_sensitive": false}), &opts).unwrap();
        assert_eq!(rep.result["text"], "HN và HN");
        let rep_case = run("find-and-replace", &json!({"text": "Hà Nội và hà nội", "find": "Ha Noi", "replace": "HN", "diacritic_insensitive": true}), &opts).unwrap();
        assert_eq!(rep_case.result["text"], "HN và hà nội");
        let red = run("redact-sensitive-data", &json!({"text": "Email a@b.com phone 0912345678 CCCD 012345678901 thẻ 4111 1111 1111 1111 fake 1234 5678 9012 3456 IP 1.2.3.4"}), &opts).unwrap();
        let rs = red.result["text"].as_str().unwrap();
        assert!(
            rs.contains("[EMAIL]")
                && rs.contains("[PHONE]")
                && rs.contains("[ID]")
                && rs.contains("[CARD]")
                && rs.contains("1234 5678 9012 3456")
                && rs.contains("[IP]")
        );
    }
}
