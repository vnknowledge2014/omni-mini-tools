//! HTTP code generators, SSRF-hardened HTTP client, and SQL IN/INSERT generators.

use crate::common::*;
use gap_net::{GapNetError, HttpClient, HttpRequest, PqcTlsMode, TlsClientConfig};
use gap_sec::egress::{EgressGuard, EgressPolicy};
use omni_utility_core::{ErrorCode, Result, ToolError};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

const SYSTEM_CA_BUNDLE_PATHS: &[&str] = &[
    "/etc/ssl/cert.pem",
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/ca-bundle.pem",
];

static SYSTEM_TLS: LazyLock<Option<TlsClientConfig>> = LazyLock::new(|| {
    if let Some(env_path) = std::env::var_os("SSL_CERT_FILE") {
        if !env_path.is_empty() {
            if let Ok(bundle) = std::fs::read(&env_path) {
                if !bundle.is_empty() {
                    if let Ok(cfg) = TlsClientConfig::from_pem_bundle_with_pqc(
                        &bundle,
                        None,
                        None,
                        PqcTlsMode::HybridPreferred,
                    ) {
                        return Some(cfg);
                    }
                }
            }
        }
    }
    for path in SYSTEM_CA_BUNDLE_PATHS {
        if let Ok(bundle) = std::fs::read(path) {
            if !bundle.is_empty() {
                if let Ok(cfg) = TlsClientConfig::from_pem_bundle_with_pqc(
                    &bundle,
                    None,
                    None,
                    PqcTlsMode::HybridPreferred,
                ) {
                    return Some(cfg);
                }
            }
        }
    }
    None
});

type ParsedRequest = (String, String, Vec<(String, String)>, Option<String>);

fn parse_http_request(input: &Value) -> Result<ParsedRequest> {
    if let Some(curl) = str_field(input, &["curl", "command"]) {
        let mut method = "GET".to_owned();
        let mut url = String::new();
        let mut headers = Vec::new();
        let mut body = None;
        let mut force_get = false;
        let tokens = shell_words::split(curl)
            .unwrap_or_else(|_| curl.split_whitespace().map(ToOwned::to_owned).collect());
        let mut i = 0;
        while i < tokens.len() {
            match tokens[i].as_str() {
                "-X" | "--request" => {
                    if let Some(m) = tokens.get(i + 1) {
                        method = m.to_uppercase();
                        i += 1;
                    }
                }
                "-H" | "--header" => {
                    if let Some(h) = tokens.get(i + 1) {
                        if let Some((k, v)) = h.split_once(':') {
                            headers.push((k.trim().to_owned(), v.trim().to_owned()));
                        }
                        i += 1;
                    }
                }
                "-A" | "--user-agent" => {
                    if let Some(ua) = tokens.get(i + 1) {
                        headers.push(("User-Agent".to_owned(), ua.clone()));
                        i += 1;
                    }
                }
                "-e" | "--referer" => {
                    if let Some(r) = tokens.get(i + 1) {
                        headers.push(("Referer".to_owned(), r.clone()));
                        i += 1;
                    }
                }
                "-b" | "--cookie" => {
                    if let Some(ck) = tokens.get(i + 1) {
                        headers.push(("Cookie".to_owned(), ck.clone()));
                        i += 1;
                    }
                }
                "-u" | "--user" => {
                    if let Some(cred) = tokens.get(i + 1) {
                        headers.push((
                            "Authorization".to_owned(),
                            format!("Basic {}", b64(cred.as_bytes())),
                        ));
                        i += 1;
                    }
                }
                "--json" => {
                    if let Some(b) = tokens.get(i + 1) {
                        headers.push(("Content-Type".to_owned(), "application/json".to_owned()));
                        headers.push(("Accept".to_owned(), "application/json".to_owned()));
                        body = Some(b.clone());
                        i += 1;
                    }
                }
                "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-urlencode" | "-F"
                | "--form" => {
                    if let Some(b) = tokens.get(i + 1) {
                        body = Some(b.clone());
                        i += 1;
                    }
                }
                "-G" | "--get" => force_get = true,
                t if !t.starts_with('-') && url.is_empty() && t.contains("://") => {
                    url = t.to_owned();
                }
                _ => {}
            }
            i += 1;
        }
        if url.is_empty() {
            return Err(ToolError::field("curl", "không tìm thấy URL"));
        }
        if force_get {
            method = "GET".to_owned();
        } else if body.is_some() && method == "GET" {
            method = "POST".to_owned();
        }
        Ok((method, url, headers, body))
    } else {
        let url = str_field(input, &["url"])
            .ok_or_else(|| ToolError::field("url", "thiếu URL"))?
            .to_owned();
        let method = str_field(input, &["method"])
            .unwrap_or("GET")
            .to_uppercase();
        let headers = input
            .get("headers")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_owned()))
                    .collect()
            })
            .unwrap_or_default();
        let body = str_field(input, &["body", "data"]).map(ToOwned::to_owned);
        Ok((method, url, headers, body))
    }
}

fn shell_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.:/@%+=,?".contains(c))
    {
        s.to_owned()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

fn build_request(
    target: &str,
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&str>,
) -> String {
    match target {
        "fetch" => {
            let mut opts = vec![format!("method: {:?}", method)];
            if !headers.is_empty() {
                let hs = headers
                    .iter()
                    .map(|(k, v)| format!("{:?}: {:?}", k, v))
                    .collect::<Vec<_>>()
                    .join(", ");
                opts.push(format!("headers: {{ {hs} }}"));
            }
            if let Some(b) = body {
                opts.push(format!("body: {:?}", b));
            }
            format!(
                "const res = await fetch({url:?}, {{\n  {}\n}});\nconst data = await res.json();",
                opts.join(",\n  ")
            )
        }
        "axios" => {
            let mut parts = vec![
                format!("method: {:?}", method.to_lowercase()),
                format!("url: {:?}", url),
            ];
            if !headers.is_empty() {
                let hs = headers
                    .iter()
                    .map(|(k, v)| format!("{:?}: {:?}", k, v))
                    .collect::<Vec<_>>()
                    .join(", ");
                parts.push(format!("headers: {{ {hs} }}"));
            }
            if let Some(b) = body {
                if let Ok(parsed) = serde_json::from_str::<Value>(b) {
                    parts.push(format!("data: {parsed}"));
                } else {
                    parts.push(format!("data: {:?}", b));
                }
            }
            format!(
                "const {{ data }} = await axios({{\n  {}\n}});",
                parts.join(",\n  ")
            )
        }
        "httpie" => {
            let mut s = format!("http {method} {}", shell_quote(url));
            for (k, v) in headers {
                s.push(' ');
                s.push_str(&shell_quote(&format!("{k}:{v}")));
            }
            if let Some(b) = body {
                s.push_str(&format!(" <<< {}", shell_quote(b)));
            }
            s
        }
        "python" | "requests" => {
            let mut lines = vec!["import requests".to_owned()];
            let hdr_map: Map<String, Value> = headers
                .iter()
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect();
            let mut args = vec![format!("{:?}", method), format!("{:?}", url)];
            if !hdr_map.is_empty() {
                lines.push(format!(
                    "headers = {}",
                    serde_json::to_string_pretty(&hdr_map).unwrap_or_else(|_| "{}".into())
                ));
                args.push("headers=headers".to_owned());
            }
            if let Some(b) = body {
                if serde_json::from_str::<Value>(b).is_ok() {
                    lines.push(format!("payload = {b}"));
                    args.push("json=payload".to_owned());
                } else {
                    lines.push(format!("data = {:?}", b));
                    args.push("data=data".to_owned());
                }
            }
            lines.push(format!("res = requests.request({})", args.join(", ")));
            lines.push("print(res.status_code, res.text)".to_owned());
            lines.join("\n")
        }
        "node" | "nodejs" => {
            let hdr_map: Map<String, Value> = headers
                .iter()
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect();
            let opts = json!({
                "method": method,
                "headers": hdr_map
            });
            let body_write = body.map_or_else(String::new, |b| format!("req.write({:?});\n", b));
            format!(
                "import https from 'node:https';\nconst req = https.request({url:?}, {}, (res) => {{\n  let data = '';\n  res.on('data', (c) => data += c);\n  res.on('end', () => console.log(res.statusCode, data));\n}});\n{body_write}req.end();",
                serde_json::to_string_pretty(&opts).unwrap_or_else(|_| "{}".into())
            )
        }
        _ => {
            let mut s = format!("curl -X {method} {}", shell_quote(url));
            for (k, v) in headers {
                s.push_str(&format!(" -H {}", shell_quote(&format!("{k}: {v}"))));
            }
            if let Some(b) = body {
                s.push_str(&format!(" -d {}", shell_quote(b)));
            }
            s
        }
    }
}

pub(super) fn curl_convert_or_gen(slug: &str, input: &Value) -> Result<Value> {
    let (method, url, headers, body) = parse_http_request(input)?;
    let target = if slug == "curl-converter" {
        str_field(input, &["to", "target"]).unwrap_or("fetch")
    } else {
        match slug {
            "fetch-code-generator" => "fetch",
            "axios-code-generator" => "axios",
            "httpie-generator" => "httpie",
            _ => "curl",
        }
    };
    Ok(json!({
        "text": build_request(target, &method, &url, &headers, body.as_deref()),
        "method": method,
        "url": url
    }))
}

pub(super) fn http_request_tool(input: &Value) -> Result<Value> {
    let (method, url, headers, body) = parse_http_request(input)?;
    let http_method = http::Method::from_bytes(method.as_bytes())
        .map_err(|_| ToolError::field("method", format!("method HTTP không hợp lệ: {method}")))?;
    let timeout_secs = u64_or(input, "timeout_secs", 15).clamp(1, 30);
    let max_redirects = if bool_or(input, "follow_redirects", false) {
        u64_or(input, "max_redirects", 3).min(3) as usize
    } else {
        0
    };

    // Enforce SSRF EgressGuard strictly with default policy (never allow_private).
    let guard = EgressGuard::new(EgressPolicy::default());
    let _pinned = guard
        .check_and_pin(&url)
        .map_err(|e| ToolError::new(ErrorCode::NetworkDenied, e.to_string()))?;

    let client = HttpClient::new(EgressPolicy::default())
        .with_optional_tls(SYSTEM_TLS.clone())
        .with_timeout(Duration::from_secs(timeout_secs))
        .with_max_response_bytes(2 * 1024 * 1024)
        .with_max_redirects(max_redirects);

    let mut req = HttpRequest::new(http_method, url)
        .with_timeout(Duration::from_secs(timeout_secs))
        .with_max_response_bytes(2 * 1024 * 1024)
        .with_max_redirects(max_redirects);
    for (k, v) in &headers {
        req = req
            .with_header_str(k, v)
            .map_err(|e| ToolError::field("headers", e.to_string()))?;
    }
    if let Some(b) = body {
        req.body = bytes::Bytes::from(b.into_bytes());
    }

    let t0 = Instant::now();
    match client.send_blocking(req) {
        Ok(resp) => {
            let elapsed_ms = t0.elapsed().as_millis() as u64;
            let status = resp.status.as_u16();
            let mut body_text = String::from_utf8_lossy(&resp.body).into_owned();
            const MAX_TEXT: usize = 2_000_000;
            if body_text.len() > MAX_TEXT {
                let mut end = MAX_TEXT;
                while !body_text.is_char_boundary(end) {
                    end -= 1;
                }
                body_text.truncate(end);
            }
            let mut resp_headers = BTreeMap::<String, Value>::new();
            for (name, val) in &resp.headers {
                let key = name.as_str().to_owned();
                let v_str = val.to_str().unwrap_or("").to_owned();
                match resp_headers.get_mut(&key) {
                    None => {
                        resp_headers.insert(key, Value::String(v_str));
                    }
                    Some(Value::Array(arr)) => arr.push(Value::String(v_str)),
                    Some(prev) => {
                        let first = prev.take();
                        *prev = Value::Array(vec![first, Value::String(v_str)]);
                    }
                }
            }
            Ok(json!({
                "status": status,
                "headers": resp_headers,
                "body": body_text,
                "final_url": resp.final_url,
                "version": format!("{:?}", resp.version),
                "bytes": resp.body.len(),
                "elapsed_ms": elapsed_ms
            }))
        }
        Err(GapNetError::Egress(e)) => Err(ToolError::new(ErrorCode::NetworkDenied, e.to_string())),
        Err(e @ GapNetError::RedirectDenied { .. }) => {
            Err(ToolError::new(ErrorCode::NetworkDenied, e.to_string()))
        }
        Err(e @ GapNetError::BodyTooLarge { .. }) => {
            Err(ToolError::new(ErrorCode::TooLarge, e.to_string()))
        }
        Err(GapNetError::InvalidConfig(msg) | GapNetError::InvalidSniHost { reason: msg, .. }) => {
            Err(ToolError::field("url", msg))
        }
        Err(e) => Ok(json!({
            "error": e.to_string(),
            "status": 0,
            "elapsed_ms": t0.elapsed().as_millis() as u64
        })),
    }
}

// ---------------------------------------------------------------------------
// SQL IN & INSERT generators
// ---------------------------------------------------------------------------

fn quote_sql_ident(name: &str, dialect: &str) -> String {
    match dialect {
        "mysql" => format!("`{}`", name.replace('`', "``")),
        "sqlserver" | "tsql" => format!("[{}]", name.replace(']', "]]")),
        _ => format!("\"{}\"", name.replace('"', "\"\"")),
    }
}

fn format_sql_str(s: &str, dialect: &str) -> String {
    let esc = s.replace('\'', "''");
    if matches!(dialect, "sqlserver" | "tsql") && !s.is_ascii() {
        format!("N'{esc}'")
    } else {
        format!("'{esc}'")
    }
}

fn format_sql_val(v: &Value, dialect: &str) -> String {
    let bool_lit = |b: bool| match dialect {
        "sqlserver" | "tsql" | "sqlite" => if b { "1" } else { "0" }.to_owned(),
        _ => if b { "TRUE" } else { "FALSE" }.to_owned(),
    };
    match v {
        Value::Null => "NULL".to_owned(),
        Value::Bool(b) => bool_lit(*b),
        Value::Number(n) => n.to_string(),
        Value::String(s) => format_sql_str(s, dialect),
        other => format_sql_str(&other.to_string(), dialect),
    }
}

pub(super) fn sql_in(input: &Value) -> Result<Value> {
    let dialect = str_field(input, &["dialect"])
        .unwrap_or("ansi")
        .to_ascii_lowercase();
    let mode = str_field(input, &["type", "value_type"])
        .unwrap_or("auto")
        .to_ascii_lowercase();
    let column = str_field(input, &["column", "col"]);
    let not_in = bool_or(input, "not_in", false);
    let dedupe = bool_or(input, "dedupe", false);

    let mut raw_items: Vec<Value> = Vec::new();
    if let Some(arr) = input.get("values").and_then(Value::as_array) {
        raw_items.extend(arr.iter().cloned());
    } else {
        let raw = str_field(input, &["values", "text", "list"]).unwrap_or("");
        for tok in raw.split([',', '\n', ';']) {
            let t = tok.trim();
            if !t.is_empty() {
                raw_items.push(Value::String(t.to_owned()));
            }
        }
    }

    let mut formatted = Vec::new();
    let mut seen = BTreeSet::new();
    for item in raw_items {
        let sql_lit = match item {
            Value::Null => "NULL".to_owned(),
            Value::Bool(b) => format_sql_val(&Value::Bool(b), &dialect),
            Value::Number(n) => {
                if mode == "string" {
                    format_sql_str(&n.to_string(), &dialect)
                } else {
                    n.to_string()
                }
            }
            Value::String(s) => {
                let s = s.trim();
                let is_clean_number = if mode == "number" {
                    s.parse::<f64>().is_ok()
                } else if mode == "string" {
                    false
                } else {
                    // Preserve leading-zero strings like "007" as strings unless explicitly numeric!
                    let digits_part = s.strip_prefix('-').unwrap_or(s);
                    let has_leading_zero = digits_part.starts_with('0')
                        && digits_part.len() > 1
                        && !digits_part.starts_with("0.");
                    !has_leading_zero && (s.parse::<i64>().is_ok() || s.parse::<f64>().is_ok())
                };
                if is_clean_number {
                    s.to_owned()
                } else if mode == "auto" && s.eq_ignore_ascii_case("null") {
                    "NULL".to_owned()
                } else {
                    format_sql_str(s, &dialect)
                }
            }
            other => format_sql_str(&other.to_string(), &dialect),
        };
        if !dedupe || seen.insert(sql_lit.clone()) {
            formatted.push(sql_lit);
        }
    }

    let batch_size = u64_or(
        input,
        "batch_size",
        if dialect == "oracle" { 1000 } else { 0 },
    ) as usize;
    let op = if not_in { "NOT IN" } else { "IN" };

    let sql = if batch_size > 0 && formatted.len() > batch_size {
        let joiner = if not_in { " AND " } else { " OR " };
        let col_prefix = column.map_or_else(String::new, |c| {
            format!("{} ", quote_sql_ident(c, &dialect))
        });
        formatted
            .chunks(batch_size)
            .map(|c| format!("{col_prefix}{op} ({})", c.join(", ")))
            .collect::<Vec<_>>()
            .join(joiner)
    } else if let Some(c) = column {
        format!(
            "{} {op} ({})",
            quote_sql_ident(c, &dialect),
            formatted.join(", ")
        )
    } else {
        format!("({})", formatted.join(", "))
    };

    Ok(json!({"sql": sql, "count": formatted.len(), "dialect": dialect}))
}

pub(super) fn sql_insert(input: &Value) -> Result<Value> {
    let table = str_field(input, &["table"]).unwrap_or("data");
    let dialect = str_field(input, &["dialect"])
        .unwrap_or("ansi")
        .to_ascii_lowercase();
    let table_id = quote_sql_ident(table, &dialect);

    let mut columns: Vec<String> = input
        .get("columns")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let mut rows: Vec<Value> = input
        .get("rows")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    // Parse raw JSON, CSV, or TSV when `rows` isn't provided directly.
    if rows.is_empty() {
        if let Some(raw) = str_field(input, &["json", "csv", "text", "data"]) {
            let trimmed = raw.trim();
            if trimmed.starts_with('[') || trimmed.starts_with('{') {
                if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                    if let Some(arr) = v.as_array() {
                        rows = arr.clone();
                    } else if v.is_object() {
                        rows = vec![v];
                    }
                }
            } else if !trimmed.is_empty() {
                let delim = if trimmed.lines().next().is_some_and(|l| l.contains('\t')) {
                    b'\t'
                } else {
                    b','
                };
                let mut rdr = csv::ReaderBuilder::new()
                    .delimiter(delim)
                    .flexible(true)
                    .from_reader(trimmed.as_bytes());
                if let Ok(hdrs) = rdr.headers() {
                    if columns.is_empty() {
                        columns = hdrs.iter().map(ToOwned::to_owned).collect();
                    }
                    for rec in rdr.records().flatten() {
                        let arr: Vec<Value> = rec
                            .iter()
                            .map(|cell| {
                                let c = cell.trim();
                                if c.is_empty() || c.eq_ignore_ascii_case("null") {
                                    Value::Null
                                } else if c.eq_ignore_ascii_case("true") {
                                    Value::Bool(true)
                                } else if c.eq_ignore_ascii_case("false") {
                                    Value::Bool(false)
                                } else if let Ok(i) = c.parse::<i64>() {
                                    json!(i)
                                } else if let Ok(f) = c.parse::<f64>() {
                                    json!(f)
                                } else {
                                    Value::String(cell.to_owned())
                                }
                            })
                            .collect();
                        rows.push(Value::Array(arr));
                    }
                }
            }
        }
    }

    // Auto-infer columns from row objects if `columns` was omitted!
    if columns.is_empty() {
        let mut seen = BTreeSet::new();
        for row in &rows {
            if let Some(obj) = row.as_object() {
                for k in obj.keys() {
                    if seen.insert(k.clone()) {
                        columns.push(k.clone());
                    }
                }
            }
        }
    }

    let col_list = columns
        .iter()
        .map(|c| quote_sql_ident(c, &dialect))
        .collect::<Vec<_>>()
        .join(", ");

    let mut tuples: Vec<String> = Vec::with_capacity(rows.len());
    for row in &rows {
        let vals: Vec<String> = if let Some(obj) = row.as_object() {
            columns
                .iter()
                .map(|c| format_sql_val(obj.get(c).unwrap_or(&Value::Null), &dialect))
                .collect()
        } else if let Some(arr) = row.as_array() {
            if columns.is_empty() {
                arr.iter().map(|v| format_sql_val(v, &dialect)).collect()
            } else {
                (0..columns.len())
                    .map(|i| format_sql_val(arr.get(i).unwrap_or(&Value::Null), &dialect))
                    .collect()
            }
        } else {
            vec![]
        };
        tuples.push(format!("({})", vals.join(", ")));
    }

    let batch_size = u64_or(
        input,
        "batch_size",
        if bool_or(input, "multi_row", false) {
            100
        } else {
            1
        },
    )
    .max(1) as usize;
    let mut sql = String::new();
    for chunk in tuples.chunks(batch_size) {
        if col_list.is_empty() {
            sql.push_str(&format!(
                "INSERT INTO {table_id} VALUES {};\n",
                chunk.join(", ")
            ));
        } else if chunk.len() == 1 {
            sql.push_str(&format!(
                "INSERT INTO {table_id} ({col_list}) VALUES {};\n",
                chunk[0]
            ));
        } else {
            sql.push_str(&format!(
                "INSERT INTO {table_id} ({col_list}) VALUES\n  {};\n",
                chunk.join(",\n  ")
            ));
        }
    }
    Ok(json!({"sql": sql, "rows": tuples.len(), "dialect": dialect}))
}
