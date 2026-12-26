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
    "minify-css",
    "format-html",
    "minify-html",
    "format-sql",
    "minify-sql",
    "format-xml",
    "validate-xml",
    "format-yaml",
    "hash-generator",
    "file-hash-calculator",
    "hex-viewer",
    "mime-type-lookup",
    "jwt-decode",
    "jwt-security-checker",
    "jwt-generator",
    "keypair-generator",
    "rsa-key-generator",
    "ssh-key-generator",
    "random-string-generator",
    "secret-key-generator",
    "nanoid-generator",
    "uuid-generator",
    "totp-generator",
    "random-base64",
    "random-hex",
    "ip-address-converter",
    "ip-range-to-cidr",
    "ipv6-calculator",
    "ipv4-subnet-calculator",
    "cidr-splitter",
    "curl-converter",
    "curl-generator",
    "fetch-code-generator",
    "axios-code-generator",
    "httpie-generator",
    "http-request",
    "regex-tester",
    "regex-extractor",
    "regex-splitter",
    "regex-library",
    "semver-parser",
    "compare-semver",
    "sql-in-clause-generator",
    "sql-insert-generator",
    "timestamp-converter",
    "current-unix-timestamp",
    "cron-explainer",
    "url-parser",
    "query-string-parser",
    "query-string-builder",
    "strip-utm-params",
    "github-url-parser",
    "commit-message-generator",
    "git-branch-namer",
    "gitignore-generator",
    "git-cheatsheet",
    "http-status-lookup",
    "http-header-lookup",
    "chmod-calculator",
    "ascii-table",
    "number-base-converter",
    "user-agent-parser",
    "browser-info",
    "keyboard-tester",
    "web-playground",
    "javascript-runner",
];

/// Pretty-print CSS (used by `design.rs` CSS tools).
pub fn pretty_css_public(css: &str) -> String {
    format::pretty_css(css)
}

/// Run a developer tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let out: Value = match slug {
        "minify-css" => {
            let raw = text(input)?;
            if str_field(input, &["mode"]).is_some_and(|m| m.eq_ignore_ascii_case("format")) {
                serde_json::json!({"text": format::pretty_css(&raw)})
            } else {
                let keep_license = bool_or(input, "keep_license", false);
                serde_json::json!({"text": format::minify_css_opts(&raw, keep_license)})
            }
        }
        "format-html" => {
            let raw = text(input)?;
            let indent = u64_or(input, "indent", 2).clamp(1, 8) as usize;
            let keep_comments = bool_or(input, "keep_comments", false);
            serde_json::json!({"text": format::pretty_html_opts(&raw, indent, keep_comments)})
        }
        "minify-html" => {
            let raw = text(input)?;
            let keep_comments = bool_or(input, "keep_comments", false);
            serde_json::json!({"text": format::minify_html_opts(&raw, keep_comments)})
        }
        "format-sql" => {
            let raw = text(input)?;
            let indent = u64_or(input, "indent", 2).clamp(1, 8) as usize;
            let uppercase = bool_or(input, "uppercase", true);
            let dialect = str_field(input, &["dialect"])
                .unwrap_or("standard")
                .to_ascii_lowercase();
            serde_json::json!({"text": format::format_sql_opts(&raw, indent, uppercase, &dialect)})
        }
        "minify-sql" => {
            let raw = text(input)?;
            let keep_comments = bool_or(input, "keep_comments", false);
            serde_json::json!({"text": format::minify_sql_opts(&raw, keep_comments)})
        }
        "format-xml" | "validate-xml" => {
            let raw = text(input)?;
            let indent = u64_or(input, "indent", 2).clamp(1, 8) as usize;
            let minify = bool_or(input, "minify", false)
                || str_field(input, &["mode"]).is_some_and(|m| m.eq_ignore_ascii_case("minify"));
            let keep_comments = bool_or(input, "keep_comments", true);
            format::handle_xml(slug, &raw, indent, minify, keep_comments)?
        }
        "format-yaml" => {
            let raw = text(input)?;
            let indent = u64_or(input, "indent", 2).clamp(1, 8) as usize;
            let sort_keys = bool_or(input, "sort_keys", false);
            format::format_yaml_opts(&raw, indent, sort_keys)?
        }
        "hash-generator" => jwt_crypto::hash_text(input)?,
        "file-hash-calculator" => jwt_crypto::hash_file(input, opts)?,
        "hex-viewer" => url_git_ref::hex_viewer(input, opts)?,
        "mime-type-lookup" => url_git_ref::mime_lookup(input, opts)?,
        "jwt-decode" => jwt_crypto::decode_jwt(input, opts)?,
        "jwt-security-checker" => jwt_crypto::audit_jwt(input, opts)?,
        "jwt-generator" => jwt_crypto::sign_jwt(input, opts)?,
        "keypair-generator" => jwt_crypto::generate_keypair(input)?,
        "rsa-key-generator" => jwt_crypto::generate_rsa(input)?,
        "ssh-key-generator" => jwt_crypto::generate_ssh(input)?,
        "random-string-generator"
        | "secret-key-generator"
        | "nanoid-generator"
        | "uuid-generator"
        | "random-base64"
        | "random-hex" => jwt_crypto::random_tool(slug, input)?,
        "totp-generator" => jwt_crypto::totp_tool(input, opts)?,
        "ip-address-converter" => net::convert_ip(input)?,
        "ip-range-to-cidr" => net::range_to_cidr(input)?,
        "ipv6-calculator" => net::ipv6_calc(input)?,
        "ipv4-subnet-calculator" => net::subnet_calc(input)?,
        "cidr-splitter" => net::split_cidr(input)?,
        "curl-converter"
        | "curl-generator"
        | "fetch-code-generator"
        | "axios-code-generator"
        | "httpie-generator" => http_sql::curl_convert_or_gen(slug, input)?,
        "http-request" => http_sql::http_request_tool(input)?,
        "regex-tester" | "regex-extractor" | "regex-splitter" => {
            regex_semver_time::regex_tools(slug, input)?
        }
        "regex-library" => regex_semver_time::regex_library(input),
        "semver-parser" | "compare-semver" => regex_semver_time::semver_tools(slug, input)?,
        "sql-in-clause-generator" => http_sql::sql_in(input)?,
        "sql-insert-generator" => http_sql::sql_insert(input)?,
        "timestamp-converter" => regex_semver_time::convert_timestamp(input, opts)?,
        "current-unix-timestamp" => regex_semver_time::current_timestamp(opts),
        "cron-explainer" => regex_semver_time::explain_cron(input, opts)?,
        "url-parser"
        | "query-string-parser"
        | "query-string-builder"
        | "strip-utm-params"
        | "github-url-parser" => url_git_ref::url_tools(slug, input)?,
        "commit-message-generator" => url_git_ref::git_commit_message(input),
        "git-branch-namer" => url_git_ref::git_branch_name(input),
        "gitignore-generator" => url_git_ref::git_gitignore(input),
        "git-cheatsheet" => url_git_ref::git_commands(input),
        "http-status-lookup" => url_git_ref::http_status_lookup(input),
        "http-header-lookup" => url_git_ref::http_header_lookup(input),
        "chmod-calculator" => url_git_ref::chmod_calc(input)?,
        "ascii-table" => url_git_ref::ascii_table(input),
        "number-base-converter" => url_git_ref::base_convert(input)?,
        "user-agent-parser" | "browser-info" => url_git_ref::ua_tools(slug, input)?,
        "keyboard-tester" => url_git_ref::keyboard_tool(input)?,
        "web-playground" | "javascript-runner" => return playground::run_playground(slug, input),
        _ => {
            return Err(ToolError::new(
                ErrorCode::NotFound,
                format!("dev handler does not support `{slug}`"),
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
            "minify-css",
            &json!({ "text": "body {\n  color: #fff;\n  margin: 0px;\n}" }),
            &opts,
        )
        .expect("minify-css");
        let css_out = extract_out(&min_css.result);
        assert!(css_out.contains("body{") && !css_out.contains('\n'));

        let html_in = "<div>  <span>  Omni Utility  </span>  </div>";
        let min_html = run("minify-html", &json!({ "text": html_in }), &opts).expect("minify-html");
        let html_out = extract_out(&min_html.result);
        assert!(html_out.contains("Omni Utility") && html_out.len() < html_in.len());

        let fmt_sql = run(
            "format-sql",
            &json!({ "text": "select id,name from users where active=1" }),
            &opts,
        )
        .expect("format-sql");
        let sql_out = extract_out(&fmt_sql.result);
        assert!(sql_out.to_ascii_uppercase().contains("SELECT"));
        assert!(sql_out.to_ascii_uppercase().contains("FROM"));

        let min_sql = run(
            "minify-sql",
            &json!({ "text": "SELECT id, name\nFROM users\nWHERE active = 1" }),
            &opts,
        )
        .expect("minify-sql");
        let min_sql_out = extract_out(&min_sql.result);
        assert!(!min_sql_out.contains('\n'));
        assert!(min_sql_out.to_ascii_uppercase().contains("SELECT"));
    }

    #[test]
    fn dev_upgrades_xml_sql_yaml_css_cron_net_jwt_keys_regex_boa() {
        let opts = ExecuteOptions::default();

        // XML formatting & line/col diagnostics
        let xml = run(
            "format-xml",
            &json!({"text": "<root><!--c--><metadata><a><![CDATA[<x&y>]]></a></metadata></root>"}),
            &opts,
        )
        .expect("xml fmt");
        let xml_s = xml.result["text"].as_str().unwrap();
        assert!(xml_s.contains("<!--c-->"));
        assert!(xml_s.contains("<metadata>"));
        assert!(xml_s.contains("<![CDATA[<x&y>]]>"));

        let xml_bad = run(
            "validate-xml",
            &json!({"text": "<root>\n  <a></root>"}),
            &opts,
        )
        .expect("xml err");
        assert_eq!(xml_bad.result["valid"], false);
        assert!(xml_bad.result["line"].as_u64().unwrap_or(0) >= 1);

        // SQL operators <= >= != <> intact
        let sql = run(
            "format-sql",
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
            "format-yaml",
            &json!({"text": "b: 1\na:\n  z: 2\n  y: [3, 4]\n", "indent": 4}),
            &opts,
        )
        .expect("yaml fmt");
        let yaml_s = yaml.result["text"].as_str().unwrap();
        assert!(yaml_s.contains("b: 1"));
        assert!(yaml_s.contains("    z: 2"));

        // CSS minify preserves descendant :hover
        let css = run(
            "minify-css",
            &json!({"text": "div :hover { color: red; }"}),
            &opts,
        )
        .expect("css min");
        assert!(css.result["text"].as_str().unwrap().contains("div :hover"));

        // Cron Unix 0-7, aliases, ranges, next 10
        let cron = run(
            "cron-explainer",
            &json!({"expr": "0 9 * * MON-FRI", "next": 10}),
            &opts,
        )
        .expect("cron");
        assert_eq!(cron.result["next"].as_array().unwrap().len(), 10);

        // Networking
        let cidr = run(
            "ip-range-to-cidr",
            &json!({"start": "192.168.1.0", "end": "192.168.1.255"}),
            &opts,
        )
        .unwrap();
        assert_eq!(cidr.result["cidrs"], json!(["192.168.1.0/24"]));
        let sub = run(
            "ipv4-subnet-calculator",
            &json!({"cidr": "10.0.0.0/31"}),
            &opts,
        )
        .unwrap();
        assert_eq!(sub.result["usable_hosts"], "2");
        let v6 = run("ipv6-calculator", &json!({"ip": "2001:db8::1/64"}), &opts).unwrap();
        assert!(v6.result["reverse_dns"]
            .as_str()
            .unwrap()
            .ends_with(".ip6.arpa"));

        // JWT sign (object payload, HS512, exp_secs) & decode/audit
        let jwt = run("jwt-generator", &json!({"payload": {"sub": "u1"}, "secret": "s3cr3t", "alg": "HS512", "exp_secs": 3600}), &opts).unwrap();
        let tok = jwt.result["token"].as_str().unwrap();
        let dec = run(
            "jwt-decode",
            &json!({"token": format!("Bearer {tok}"), "secret": "s3cr3t"}),
            &opts,
        )
        .unwrap();
        assert_eq!(dec.result["signature_valid"], true);

        // Keypair (P-256 / P-384 / Ed25519), SSH, Hash (BLAKE3+HMAC), TOTP
        let kp = run("keypair-generator", &json!({"alg": "p256"}), &opts).unwrap();
        assert!(kp.result["public_jwk"]["crv"] == "P-256");
        let ssh = run(
            "ssh-key-generator",
            &json!({"alg": "ed25519", "comment": "a@b"}),
            &opts,
        )
        .unwrap();
        assert!(ssh.result["public_key"]
            .as_str()
            .unwrap()
            .starts_with("ssh-ed25519 "));
        let h = run(
            "hash-generator",
            &json!({"text": "abc", "alg": "blake3"}),
            &opts,
        )
        .unwrap();
        assert_eq!(h.result["hex"].as_str().unwrap().len(), 64);
        assert!(run(
            "totp-generator",
            &json!({"secret": "JBSWY3DPEHPK3PXP", "period": 0}),
            &opts
        )
        .is_err());

        // Chmod, BigInt base convert, Semver npm ranges, Regex lookaround
        let ch = run("chmod-calculator", &json!({"mode": "4755"}), &opts).unwrap();
        assert_eq!(ch.result["symbolic"], "rwsr-xr-x");
        let bconv = run(
            "number-base-converter",
            &json!({"value": "123456789012345678901234567890", "from": 10, "to": 16}),
            &opts,
        )
        .unwrap();
        assert!(!bconv.result["result"].as_str().unwrap().is_empty());
        let sv = run(
            "compare-semver",
            &json!({"a": "1.5.2", "b": "^1.2.0"}),
            &opts,
        )
        .unwrap();
        assert_eq!(sv.result["satisfies"], true);
        let rx = run(
            "regex-tester",
            &json!({"text": "foo123 bar456", "pattern": r"(?<=foo)(?<num>\d+)"}),
            &opts,
        )
        .unwrap();
        assert_eq!(rx.result["count"], 1);
        assert_eq!(rx.result["matches"][0]["named_groups"]["num"], "123");

        // Boa JS sandbox: console capture + loop limit enforcement
        let js_ok = run(
            "javascript-runner",
            &json!({"text": "console.log('hi', 2+3); 40 + 2"}),
            &opts,
        )
        .unwrap();
        assert_eq!(js_ok.result["ok"], true);
        assert_eq!(js_ok.result["stdout"], "hi 5");
        assert_eq!(js_ok.result["result"], 42);
        let js_inf = run(
            "javascript-runner",
            &json!({"text": "while (true) {}", "max_loop_iterations": 1000}),
            &opts,
        )
        .unwrap();
        assert_eq!(js_inf.result["ok"], false);
    }
}
