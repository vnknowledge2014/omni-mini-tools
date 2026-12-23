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
    "dem-tu",
    "doi-kieu-chu",
    "chu-kieu-dep",
    "chu-in-dam",
    "chu-in-nghieng",
    "chu-viet-tay",
    "chu-bong-bong",
    "chu-hoa-nho",
    "chu-gach-ngang",
    "chu-lon-nguoc",
    "chu-kieu-sang-chu-thuong",
    "xoa-dong-trung-lap",
    "xoa-dong-trong",
    "xoa-khoang-trang-thua",
    "cat-khoang-trang-dau-cuoi",
    "dao-nguoc-dong",
    "xao-tron-dong",
    "sap-xep-dong",
    "danh-so-dong",
    "ngoac-kep-cong",
    "xoa-the-html",
    "lam-sach-van-ban",
    "loc-email-tu-van-ban",
    "loc-link-tu-van-ban",
    "loc-so-dien-thoai",
    "loc-hashtag",
    "loc-mention",
    "loc-so-tu-van-ban",
    "loc-link-markdown",
    "dem-ky-tu",
    "dem-so-dong",
    "dem-doan-van",
    "dem-so-cau",
    "thoi-gian-doc",
    "phan-tich-van-ban",
    "tim-tu-trung-lap",
    "tim-cum-tu-lap",
    "so-sanh-van-ban",
    "so-sanh-markdown",
    "so-sanh-van-ban-diff",
    "soan-thao-markdown",
    "xem-truoc-markdown",
    "markdown-sang-html",
    "html-sang-markdown",
    "tao-muc-luc-markdown",
    "dinh-dang-markdown",
    "ma-hoa-van-ban",
    "giai-ma-van-ban",
    "tim-va-thay-the",
    "che-thong-tin-nhay-cam",
    "soi-ky-tu-unicode",
    "hien-thi-khoang-trang",
    "lam-sach-duong-link",
    "tao-link-utm",
    "tao-van-ban-mau",
    "dem-ky-tu-mang-xa-hoi",
    "dinh-dang-caption",
    "tao-hashtag",
    "giu-xuong-dong-instagram",
    "chia-bai-thanh-thread",
    "chuyen-chu-hoa",
    "chuyen-chu-thuong",
    "viet-hoa-dau-cau",
    "viet-hoa-chu-cai-dau",
    "kieu-camel-case",
    "kieu-pascal-case",
    "kieu-snake-case",
    "kieu-constant-case",
    "kieu-kebab-case",
    "kieu-dot-case",
    "kieu-path-case",
    "tao-slug-url",
    "ma-hoa-base64",
    "giai-ma-base64",
    "ma-hoa-base32",
    "van-ban-sang-hex",
    "hex-sang-van-ban",
    "chuyen-van-ban-nhi-phan",
    "chuyen-van-ban-bat-phan",
    "chuyen-ma-ascii",
    "chuyen-code-point",
    "thoat-ky-tu-unicode",
    "ma-hoa-url",
    "giai-ma-url",
    "ma-hoa-thuc-the-html",
    "giai-ma-thuc-the-html",
    "ma-hoa-rot13",
    "ma-morse",
    "thoat-ky-tu-regex",
];

pub fn slug(text: &str) -> String {
    case_style::slugify(text, "-")
}

pub fn run(slug_str: &str, input: &Value, _opts: &ExecuteOptions) -> Result<ToolOutput> {
    if let Some((op, dir)) = codecs::codec_spec(slug_str) {
        return codecs::codec(op, dir, input);
    }

    match slug_str {
        "so-sanh-van-ban" | "so-sanh-markdown" | "so-sanh-van-ban-diff" => {
            return Ok(ToolOutput::json(stats_diff::diff_tool(slug_str, input)));
        }
        "lam-sach-duong-link" => {
            return Ok(ToolOutput::json(social_url_unicode::clean_link(input)?))
        }
        "tao-link-utm" => return Ok(ToolOutput::json(social_url_unicode::build_utm_link(input)?)),
        "tao-van-ban-mau" => return Ok(ToolOutput::json(social_url_unicode::lorem_tool(input))),
        _ => {}
    }

    let t = text(input)?;
    let val = match slug_str {
        "dem-tu"
        | "dem-ky-tu"
        | "dem-ky-tu-mang-xa-hoi"
        | "dem-so-dong"
        | "dem-doan-van"
        | "dem-so-cau"
        | "thoi-gian-doc"
        | "phan-tich-van-ban"
        | "tim-tu-trung-lap"
        | "tim-cum-tu-lap" => stats_diff::stats_tool(slug_str, input, &t),

        "doi-kieu-chu"
        | "chuyen-chu-hoa"
        | "chuyen-chu-thuong"
        | "viet-hoa-dau-cau"
        | "viet-hoa-chu-cai-dau"
        | "kieu-camel-case"
        | "kieu-pascal-case"
        | "kieu-snake-case"
        | "kieu-constant-case"
        | "kieu-kebab-case"
        | "kieu-dot-case"
        | "kieu-path-case" => {
            let kind = match slug_str {
                "viet-hoa-dau-cau" => "sentence",
                "doi-kieu-chu" => {
                    str_field(input, &["op", "mode", "kind", "calc", "style"]).unwrap_or("sentence")
                }
                "chuyen-chu-hoa" => "upper",
                "chuyen-chu-thuong" => "lower",
                "viet-hoa-chu-cai-dau" => "title",
                "kieu-camel-case" => "camel",
                "kieu-pascal-case" => "pascal",
                "kieu-snake-case" => "snake",
                "kieu-constant-case" => "constant",
                "kieu-kebab-case" => "kebab",
                "kieu-dot-case" => "dot",
                "kieu-path-case" => "path",
                _ => "sentence",
            };
            json!({ "text": case_style::convert_case(&t, kind) })
        }

        "tao-slug-url" => {
            let sep = str_field(input, &["sep"]).unwrap_or("-");
            let mut s = case_style::slugify(&t, sep);
            let max = u64_or(input, "max", 0) as usize;
            if max > 0 && s.chars().count() > max {
                s = s.chars().take(max).collect();
            }
            json!({ "text": s })
        }

        "chu-kieu-dep" | "chu-in-dam" | "chu-in-nghieng" | "chu-viet-tay" | "chu-bong-bong"
        | "chu-hoa-nho" | "chu-gach-ngang" | "chu-lon-nguoc" => {
            case_style::fancy_text_tool(slug_str, input, &t)
        }

        "chu-kieu-sang-chu-thuong" => json!({ "text": case_style::unstyle(&t) }),

        "ngoac-kep-cong" => {
            let style = str_field(input, &["style"]).unwrap_or("en");
            let reverse = bool_or(input, "reverse", false);
            json!({ "text": case_style::smart_quotes_opts(&t, style, reverse) })
        }

        "xoa-dong-trung-lap"
        | "xoa-dong-trong"
        | "xoa-khoang-trang-thua"
        | "cat-khoang-trang-dau-cuoi"
        | "dao-nguoc-dong"
        | "xao-tron-dong"
        | "sap-xep-dong"
        | "danh-so-dong"
        | "xoa-the-html"
        | "lam-sach-van-ban" => lines_extract::line_transform(slug_str, input, &t),

        "loc-email-tu-van-ban"
        | "loc-link-tu-van-ban"
        | "loc-so-dien-thoai"
        | "loc-hashtag"
        | "loc-mention"
        | "loc-so-tu-van-ban"
        | "loc-link-markdown" => lines_extract::extract_tool(slug_str, input, &t),

        "soan-thao-markdown"
        | "xem-truoc-markdown"
        | "markdown-sang-html"
        | "html-sang-markdown"
        | "tao-muc-luc-markdown"
        | "dinh-dang-markdown" => markdown::markdown_tool(slug_str, input, &t),

        "ma-hoa-van-ban" | "giai-ma-van-ban" => {
            return replace_crypto::crypto_tool(slug_str, input, &t);
        }

        "tim-va-thay-the" => replace_crypto::replace_tool(input, &t)?,

        "che-thong-tin-nhay-cam" => replace_crypto::redact_tool(input, &t),

        "soi-ky-tu-unicode" => social_url_unicode::inspect_unicode(&t),
        "hien-thi-khoang-trang" => social_url_unicode::show_whitespace(&t),

        "giu-xuong-dong-instagram"
        | "dinh-dang-caption"
        | "tao-hashtag"
        | "chia-bai-thanh-thread" => social_url_unicode::social_tool(slug_str, input, &t),

        _ => {
            return Err(ToolError::new(
                ErrorCode::NotFound,
                format!("không có tool {slug_str}"),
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
        if slug == "soan-thao-markdown" {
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

        let upper = run("chuyen-chu-hoa", &json!({ "text": "xin chào" }), &opts).unwrap();
        assert_eq!(extract_out("chuyen-chu-hoa", &upper.result), "XIN CHÀO");

        let slug = run(
            "tao-slug-url",
            &json!({ "text": "Omni Utility 2026!" }),
            &opts,
        )
        .unwrap();
        assert_eq!(
            extract_out("tao-slug-url", &slug.result),
            "omni-utility-2026"
        );

        let b64 = run(
            "ma-hoa-base64",
            &json!({ "text": "Infinite Agent Labs" }),
            &opts,
        )
        .unwrap();
        let b64_s = extract_out("ma-hoa-base64", &b64.result);
        let dec = run("giai-ma-base64", &json!({ "text": b64_s }), &opts).unwrap();
        assert_eq!(
            extract_out("giai-ma-base64", &dec.result),
            "Infinite Agent Labs"
        );

        let emails = run(
            "loc-email-tu-van-ban",
            &json!({ "text": "Contact user@example.com or help@example.org" }),
            &opts,
        )
        .unwrap();
        let email_out = extract_out("loc-email-tu-van-ban", &emails.result);
        assert!(email_out.contains("user@example.com") && email_out.contains("help@example.org"));

        let md = run(
            "markdown-sang-html",
            &json!({ "text": "# Hello\n\nOmni **Utility**" }),
            &opts,
        )
        .unwrap();
        let html = norm_html(&extract_out("markdown-sang-html", &md.result));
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
            "ma-hoa-van-ban",
            &json!({"text": "secret", "password": ""}),
            &opts
        )
        .is_err());
        let enc = run(
            "ma-hoa-van-ban",
            &json!({"text": "Xin chào!", "password": "pw"}),
            &opts,
        )
        .unwrap();
        let tok = enc.result["text"].as_str().unwrap();
        assert!(tok.starts_with("OMNIU1."));
        let dec = run(
            "giai-ma-van-ban",
            &json!({"text": tok, "password": "pw"}),
            &opts,
        )
        .unwrap();
        assert_eq!(dec.result["text"], "Xin chào!");

        // Vietnamese collation
        let sorted = run(
            "sap-xep-dong",
            &json!({"text": "đà\năn\nâm\nao\nbò\ndê"}),
            &opts,
        )
        .unwrap();
        assert_eq!(sorted.result["text"], "ao\năn\nâm\nbò\ndê\nđà");

        // Instagram U+2800 & thread URL rule
        let ig = run(
            "giu-xuong-dong-instagram",
            &json!({"text": "A\n\nB"}),
            &opts,
        )
        .unwrap();
        assert_eq!(ig.result["text"], "A\n\u{2800}\nB");

        // Surrogate decode & ROT47 & HTML5 entities
        let uni = run(
            "thoat-ky-tu-unicode",
            &json!({"text": r"\uD83D\uDE00\u{1F680}", "decode": true}),
            &opts,
        )
        .unwrap();
        assert_eq!(uni.result["result"], "😀🚀");
        let r47 = run(
            "ma-hoa-rot13",
            &json!({"text": "Hello!", "mode": "rot47"}),
            &opts,
        )
        .unwrap();
        let r47_back = run(
            "ma-hoa-rot13",
            &json!({"text": r47.result["result"], "mode": "rot47"}),
            &opts,
        )
        .unwrap();
        assert_eq!(r47_back.result["result"], "Hello!");
        let html_e = run(
            "giai-ma-thuc-the-html",
            &json!({"text": "&euro; &mdash; &agrave;"}),
            &opts,
        )
        .unwrap();
        assert_eq!(html_e.result["result"], "€ — à");

        // Diacritic-insensitive find/replace + Luhn PII redaction
        let rep = run("tim-va-thay-the", &json!({"text": "Hà Nội và Ha Noi", "find": "ha noi", "replace": "HN", "diacritic_insensitive": true, "case_sensitive": false}), &opts).unwrap();
        assert_eq!(rep.result["text"], "HN và HN");
        let rep_case = run("tim-va-thay-the", &json!({"text": "Hà Nội và hà nội", "find": "Ha Noi", "replace": "HN", "diacritic_insensitive": true}), &opts).unwrap();
        assert_eq!(rep_case.result["text"], "HN và hà nội");
        let red = run("che-thong-tin-nhay-cam", &json!({"text": "Email a@b.com phone 0912345678 CCCD 012345678901 thẻ 4111 1111 1111 1111 fake 1234 5678 9012 3456 IP 1.2.3.4"}), &opts).unwrap();
        let rs = red.result["text"].as_str().unwrap();
        assert!(
            rs.contains("[EMAIL]")
                && rs.contains("[SĐT]")
                && rs.contains("[SỐ GIẤY TỜ]")
                && rs.contains("[SỐ THẺ]")
                && rs.contains("1234 5678 9012 3456")
                && rs.contains("[IP]")
        );
    }
}
