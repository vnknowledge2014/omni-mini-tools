//! Developer tools: codecs are in `text`; this module covers format, hashes, JWT,
//! keys, random, networking, HTTP, regex, semver, SQL, time, URL, git, and reference tables.

mod format;
mod http_sql;
mod jwt_crypto;
mod net;
mod playground;
mod regex_semver_time;
mod url_git_ref;

use crate::common::*;
use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::Value;

pub const SLUGS: &[&str] = &[
    "thu-gon-css",
    "lam-dep-html",
    "thu-gon-html",
    "dinh-dang-sql",
    "thu-gon-sql",
    "dinh-dang-xml",
    "kiem-tra-xml",
    "dinh-dang-yaml",
    "tao-ma-bam-hash",
    "tinh-ma-bam-tep",
    "xem-ma-hex",
    "tra-cuu-mime",
    "giai-ma-jwt",
    "kiem-tra-an-toan-jwt",
    "tao-jwt",
    "tao-cap-khoa",
    "tao-khoa-rsa",
    "tao-khoa-ssh",
    "chuoi-ngau-nhien",
    "tao-khoa-bi-mat",
    "tao-nanoid",
    "tao-uuid",
    "tao-ma-totp",
    "base64-ngau-nhien",
    "hex-ngau-nhien",
    "chuyen-doi-dia-chi-ip",
    "dai-ip-sang-cidr",
    "tinh-ipv6",
    "tinh-subnet",
    "chia-cidr",
    "chuyen-doi-curl",
    "tao-lenh-curl",
    "tao-ma-fetch",
    "tao-ma-axios",
    "tao-lenh-httpie",
    "gui-yeu-cau-http",
    "kiem-tra-regex",
    "trich-xuat-bang-regex",
    "tach-chuoi-bang-regex",
    "thu-vien-regex",
    "phan-tich-semver",
    "so-sanh-semver",
    "tao-menh-de-sql-in",
    "tao-lenh-sql-insert",
    "chuyen-doi-timestamp",
    "unix-timestamp-hien-tai",
    "giai-thich-cron",
    "phan-tich-url",
    "doc-query-string",
    "tao-query-string",
    "xoa-tham-so-utm",
    "phan-tich-link-github",
    "tao-commit-message",
    "dat-ten-nhanh-git",
    "tao-file-gitignore",
    "lenh-git-thuong-dung",
    "tra-ma-trang-thai-http",
    "tra-header-http",
    "tinh-quyen-chmod",
    "bang-ma-ascii",
    "doi-he-co-so",
    "phan-tich-user-agent",
    "thong-tin-trinh-duyet",
    "kiem-tra-ban-phim",
    "san-choi-html-css-js",
    "chay-javascript",
];

/// Pretty-print CSS (used by `design.rs` CSS tools).
pub fn pretty_css_public(css: &str) -> String {
    format::pretty_css(css)
}

/// Run a developer tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let out: Value = match slug {
        "thu-gon-css" => {
            let raw = text(input)?;
            if str_field(input, &["mode"]).is_some_and(|m| m.eq_ignore_ascii_case("format")) {
                serde_json::json!({"text": format::pretty_css(&raw)})
            } else {
                let keep_license = bool_or(input, "keep_license", false);
                serde_json::json!({"text": format::minify_css_opts(&raw, keep_license)})
            }
        }
        "lam-dep-html" => {
            let raw = text(input)?;
            let indent = u64_or(input, "indent", 2).clamp(1, 8) as usize;
            let keep_comments = bool_or(input, "keep_comments", false);
            serde_json::json!({"text": format::pretty_html_opts(&raw, indent, keep_comments)})
        }
        "thu-gon-html" => {
            let raw = text(input)?;
            let keep_comments = bool_or(input, "keep_comments", false);
            serde_json::json!({"text": format::minify_html_opts(&raw, keep_comments)})
        }
        "dinh-dang-sql" => {
            let raw = text(input)?;
            let indent = u64_or(input, "indent", 2).clamp(1, 8) as usize;
            let uppercase = bool_or(input, "uppercase", true);
            let dialect = str_field(input, &["dialect"])
                .unwrap_or("standard")
                .to_ascii_lowercase();
            serde_json::json!({"text": format::format_sql_opts(&raw, indent, uppercase, &dialect)})
        }
        "thu-gon-sql" => {
            let raw = text(input)?;
            let keep_comments = bool_or(input, "keep_comments", false);
            serde_json::json!({"text": format::minify_sql_opts(&raw, keep_comments)})
        }
        "dinh-dang-xml" | "kiem-tra-xml" => {
            let raw = text(input)?;
            let indent = u64_or(input, "indent", 2).clamp(1, 8) as usize;
            let minify = bool_or(input, "minify", false)
                || str_field(input, &["mode"]).is_some_and(|m| m.eq_ignore_ascii_case("minify"));
            let keep_comments = bool_or(input, "keep_comments", true);
            format::handle_xml(slug, &raw, indent, minify, keep_comments)?
        }
        "dinh-dang-yaml" => {
            let raw = text(input)?;
            let indent = u64_or(input, "indent", 2).clamp(1, 8) as usize;
            let sort_keys = bool_or(input, "sort_keys", false);
            format::format_yaml_opts(&raw, indent, sort_keys)?
        }
        "tao-ma-bam-hash" => jwt_crypto::hash_text(input)?,
        "tinh-ma-bam-tep" => jwt_crypto::hash_file(input, opts)?,
        "xem-ma-hex" => url_git_ref::hex_viewer(input, opts)?,
        "tra-cuu-mime" => url_git_ref::mime_lookup(input, opts)?,
        "giai-ma-jwt" => jwt_crypto::decode_jwt(input, opts)?,
        "kiem-tra-an-toan-jwt" => jwt_crypto::audit_jwt(input, opts)?,
        "tao-jwt" => jwt_crypto::sign_jwt(input, opts)?,
        "tao-cap-khoa" => jwt_crypto::generate_keypair(input)?,
        "tao-khoa-rsa" => jwt_crypto::generate_rsa(input)?,
        "tao-khoa-ssh" => jwt_crypto::generate_ssh(input)?,
        "chuoi-ngau-nhien" | "tao-khoa-bi-mat" | "tao-nanoid" | "tao-uuid"
        | "base64-ngau-nhien" | "hex-ngau-nhien" => jwt_crypto::random_tool(slug, input)?,
        "tao-ma-totp" => jwt_crypto::totp_tool(input, opts)?,
        "chuyen-doi-dia-chi-ip" => net::convert_ip(input)?,
        "dai-ip-sang-cidr" => net::range_to_cidr(input)?,
        "tinh-ipv6" => net::ipv6_calc(input)?,
        "tinh-subnet" => net::subnet_calc(input)?,
        "chia-cidr" => net::split_cidr(input)?,
        "chuyen-doi-curl" | "tao-lenh-curl" | "tao-ma-fetch" | "tao-ma-axios"
        | "tao-lenh-httpie" => http_sql::curl_convert_or_gen(slug, input)?,
        "gui-yeu-cau-http" => http_sql::http_request_tool(input)?,
        "kiem-tra-regex" | "trich-xuat-bang-regex" | "tach-chuoi-bang-regex" => {
            regex_semver_time::regex_tools(slug, input)?
        }
        "thu-vien-regex" => regex_semver_time::regex_library(input),
        "phan-tich-semver" | "so-sanh-semver" => regex_semver_time::semver_tools(slug, input)?,
        "tao-menh-de-sql-in" => http_sql::sql_in(input)?,
        "tao-lenh-sql-insert" => http_sql::sql_insert(input)?,
        "chuyen-doi-timestamp" => regex_semver_time::convert_timestamp(input, opts)?,
        "unix-timestamp-hien-tai" => regex_semver_time::current_timestamp(opts),
        "giai-thich-cron" => regex_semver_time::explain_cron(input, opts)?,
        "phan-tich-url"
        | "doc-query-string"
        | "tao-query-string"
        | "xoa-tham-so-utm"
        | "phan-tich-link-github" => url_git_ref::url_tools(slug, input)?,
        "tao-commit-message" => url_git_ref::git_commit_message(input),
        "dat-ten-nhanh-git" => url_git_ref::git_branch_name(input),
        "tao-file-gitignore" => url_git_ref::git_gitignore(input),
        "lenh-git-thuong-dung" => url_git_ref::git_commands(input),
        "tra-ma-trang-thai-http" => url_git_ref::http_status_lookup(input),
        "tra-header-http" => url_git_ref::http_header_lookup(input),
        "tinh-quyen-chmod" => url_git_ref::chmod_calc(input)?,
        "bang-ma-ascii" => url_git_ref::ascii_table(input),
        "doi-he-co-so" => url_git_ref::base_convert(input)?,
        "phan-tich-user-agent" | "thong-tin-trinh-duyet" => url_git_ref::ua_tools(slug, input)?,
        "kiem-tra-ban-phim" => url_git_ref::keyboard_tool(input)?,
        "san-choi-html-css-js" | "chay-javascript" => {
            return playground::run_playground(slug, input)
        }
        _ => {
            return Err(ToolError::new(
                ErrorCode::NotFound,
                format!("dev handler không có `{slug}`"),
            ))
        }
    };
    Ok(ToolOutput::json(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn extract_out(data: &Value) -> String {
        if let Some(s) = data.get("text").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(s) = data.get("html").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(s) = data.get("yaml").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(s) = data.get("sql").and_then(Value::as_str) {
            return s.to_owned();
        }
        serde_json::to_string(data).unwrap_or_default()
    }

    #[test]
    fn dev_formatters_and_minifiers_contracts() {
        let opts = ExecuteOptions::default();

        let min_css = run(
            "thu-gon-css",
            &json!({ "text": "body {\n  color: #fff;\n  margin: 0px;\n}" }),
            &opts,
        )
        .expect("thu-gon-css");
        let css_out = extract_out(&min_css.result);
        assert!(css_out.contains("body{") && !css_out.contains('\n'));

        let html_in = "<div>  <span>  Omni Utility  </span>  </div>";
        let min_html =
            run("thu-gon-html", &json!({ "text": html_in }), &opts).expect("thu-gon-html");
        let html_out = extract_out(&min_html.result);
        assert!(html_out.contains("Omni Utility") && html_out.len() < html_in.len());

        let fmt_sql = run(
            "dinh-dang-sql",
            &json!({ "text": "select id,name from users where active=1" }),
            &opts,
        )
        .expect("dinh-dang-sql");
        let sql_out = extract_out(&fmt_sql.result);
        assert!(sql_out.to_ascii_uppercase().contains("SELECT"));
        assert!(sql_out.to_ascii_uppercase().contains("FROM"));

        let min_sql = run(
            "thu-gon-sql",
            &json!({ "text": "SELECT id, name\nFROM users\nWHERE active = 1" }),
            &opts,
        )
        .expect("thu-gon-sql");
        let min_sql_out = extract_out(&min_sql.result);
        assert!(!min_sql_out.contains('\n'));
        assert!(min_sql_out.to_ascii_uppercase().contains("SELECT"));
    }

    #[test]
    fn dev_upgrades_xml_sql_yaml_css_cron_net_jwt_keys_regex_boa() {
        let opts = ExecuteOptions::default();

        // XML formatting & line/col diagnostics
        let xml = run(
            "dinh-dang-xml",
            &json!({"text": "<root><!--c--><metadata><a><![CDATA[<x&y>]]></a></metadata></root>"}),
            &opts,
        )
        .expect("xml fmt");
        let xml_s = xml.result["text"].as_str().unwrap();
        assert!(xml_s.contains("<!--c-->"));
        assert!(xml_s.contains("<metadata>"));
        assert!(xml_s.contains("<![CDATA[<x&y>]]>"));

        let xml_bad = run(
            "kiem-tra-xml",
            &json!({"text": "<root>\n  <a></root>"}),
            &opts,
        )
        .expect("xml err");
        assert_eq!(xml_bad.result["valid"], false);
        assert!(xml_bad.result["line"].as_u64().unwrap_or(0) >= 1);

        // SQL operators <= >= != <> intact
        let sql = run(
            "dinh-dang-sql",
            &json!({"text": "select a from t where x <= 10 and y >= 2 and z != 3 and w <> 'a<=b'"}),
            &opts,
        )
        .expect("sql fmt");
        let sql_s = sql.result["text"].as_str().unwrap();
        assert!(
            sql_s.contains("<=")
                && sql_s.contains(">=")
                && sql_s.contains("!=")
                && sql_s.contains("<>")
        );

        // YAML formatter preserves keys & indents recursively
        let yaml = run(
            "dinh-dang-yaml",
            &json!({"text": "b: 1\na:\n  z: 2\n  y: [3, 4]\n", "indent": 4}),
            &opts,
        )
        .expect("yaml fmt");
        let yaml_s = yaml.result["text"].as_str().unwrap();
        assert!(yaml_s.contains("b: 1"));
        assert!(yaml_s.contains("    z: 2"));

        // CSS minify preserves descendant :hover
        let css = run(
            "thu-gon-css",
            &json!({"text": "div :hover { color: red; }"}),
            &opts,
        )
        .expect("css min");
        assert!(css.result["text"].as_str().unwrap().contains("div :hover"));

        // Cron Unix 0-7, aliases, ranges, next 10
        let cron = run(
            "giai-thich-cron",
            &json!({"expr": "0 9 * * MON-FRI", "next": 10}),
            &opts,
        )
        .expect("cron");
        assert_eq!(cron.result["next"].as_array().unwrap().len(), 10);

        // Networking
        let cidr = run(
            "dai-ip-sang-cidr",
            &json!({"start": "192.168.1.0", "end": "192.168.1.255"}),
            &opts,
        )
        .unwrap();
        assert_eq!(cidr.result["cidrs"], json!(["192.168.1.0/24"]));
        let sub = run("tinh-subnet", &json!({"cidr": "10.0.0.0/31"}), &opts).unwrap();
        assert_eq!(sub.result["usable_hosts"], "2");
        let v6 = run("tinh-ipv6", &json!({"ip": "2001:db8::1/64"}), &opts).unwrap();
        assert!(v6.result["reverse_dns"]
            .as_str()
            .unwrap()
            .ends_with(".ip6.arpa"));

        // JWT sign (object payload, HS512, exp_secs) & decode/audit
        let jwt = run("tao-jwt", &json!({"payload": {"sub": "u1"}, "secret": "s3cr3t", "alg": "HS512", "exp_secs": 3600}), &opts).unwrap();
        let tok = jwt.result["token"].as_str().unwrap();
        let dec = run(
            "giai-ma-jwt",
            &json!({"token": format!("Bearer {tok}"), "secret": "s3cr3t"}),
            &opts,
        )
        .unwrap();
        assert_eq!(dec.result["signature_valid"], true);

        // Keypair (P-256 / P-384 / Ed25519), SSH, Hash (BLAKE3+HMAC), TOTP
        let kp = run("tao-cap-khoa", &json!({"alg": "p256"}), &opts).unwrap();
        assert!(kp.result["public_jwk"]["crv"] == "P-256");
        let ssh = run(
            "tao-khoa-ssh",
            &json!({"alg": "ed25519", "comment": "a@b"}),
            &opts,
        )
        .unwrap();
        assert!(ssh.result["public_key"]
            .as_str()
            .unwrap()
            .starts_with("ssh-ed25519 "));
        let h = run(
            "tao-ma-bam-hash",
            &json!({"text": "abc", "alg": "blake3"}),
            &opts,
        )
        .unwrap();
        assert_eq!(h.result["hex"].as_str().unwrap().len(), 64);
        assert!(run(
            "tao-ma-totp",
            &json!({"secret": "JBSWY3DPEHPK3PXP", "period": 0}),
            &opts
        )
        .is_err());

        // Chmod, BigInt base convert, Semver npm ranges, Regex lookaround
        let ch = run("tinh-quyen-chmod", &json!({"mode": "4755"}), &opts).unwrap();
        assert_eq!(ch.result["symbolic"], "rwsr-xr-x");
        let bconv = run(
            "doi-he-co-so",
            &json!({"value": "123456789012345678901234567890", "from": 10, "to": 16}),
            &opts,
        )
        .unwrap();
        assert!(!bconv.result["result"].as_str().unwrap().is_empty());
        let sv = run(
            "so-sanh-semver",
            &json!({"a": "1.5.2", "b": "^1.2.0"}),
            &opts,
        )
        .unwrap();
        assert_eq!(sv.result["satisfies"], true);
        let rx = run(
            "kiem-tra-regex",
            &json!({"text": "foo123 bar456", "pattern": r"(?<=foo)(?<num>\d+)"}),
            &opts,
        )
        .unwrap();
        assert_eq!(rx.result["count"], 1);
        assert_eq!(rx.result["matches"][0]["named_groups"]["num"], "123");

        // Boa JS sandbox: console capture + loop limit enforcement
        let js_ok = run(
            "chay-javascript",
            &json!({"text": "console.log('hi', 2+3); 40 + 2"}),
            &opts,
        )
        .unwrap();
        assert_eq!(js_ok.result["ok"], true);
        assert_eq!(js_ok.result["stdout"], "hi 5");
        assert_eq!(js_ok.result["result"], 42);
        let js_inf = run(
            "chay-javascript",
            &json!({"text": "while (true) {}", "max_loop_iterations": 1000}),
            &opts,
        )
        .unwrap();
        assert_eq!(js_inf.result["ok"], false);
    }
}
