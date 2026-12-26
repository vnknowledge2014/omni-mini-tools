//! Shared helpers for tool handlers.

use base64::Engine as _;
use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError};
use serde_json::Value;
use std::path::Path;
use std::sync::{Arc, LazyLock};

/// Shared Noto Sans TrueType font embedded once for PDF and image rendering.
pub const NOTO_SANS_TTF: &[u8] = include_bytes!("../../../assets/fonts/NotoSans.ttf");

/// Shared Noto Sans Mono TrueType font embedded once for code/monospace rendering.
pub const MONO_TTF: &[u8] = include_bytes!("../../../assets/fonts/NotoSansMono.ttf");

static FONT_DB: LazyLock<Arc<resvg::usvg::fontdb::Database>> = LazyLock::new(|| {
    let mut db = resvg::usvg::fontdb::Database::new();
    db.load_system_fonts();
    db.load_font_data(NOTO_SANS_TTF.to_vec());
    db.load_font_data(MONO_TTF.to_vec());
    Arc::new(db)
});

/// Shared font database preloaded with bundled Noto Sans, Noto Sans Mono, and system fonts.
pub fn fontdb() -> Arc<resvg::usvg::fontdb::Database> {
    Arc::clone(&FONT_DB)
}

/// Default `resvg::usvg::Options` wired to [`fontdb`] so `<text>` nodes render crisply.
pub fn usvg_options() -> resvg::usvg::Options<'static> {
    resvg::usvg::Options {
        fontdb: fontdb(),
        font_family: "Noto Sans".to_owned(),
        ..resvg::usvg::Options::default()
    }
}

/// Decode base64 (tolerant of data-URI prefixes, whitespace, URL-safe `-`/`_`, and omitted `=` padding).
pub fn decode_base64(input: &str) -> Result<Vec<u8>> {
    let raw = input.split_once(',').map_or(input, |(_, b)| b);
    let mut normalized: String = raw
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            other => other,
        })
        .collect();
    if !normalized.contains('=') {
        let rem = normalized.len() % 4;
        if rem == 2 {
            normalized.push_str("==");
        } else if rem == 3 {
            normalized.push('=');
        }
    }
    base64::engine::general_purpose::STANDARD
        .decode(&normalized)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("invalid base64: {e}")))
}

/// Read the first present string field among `keys`.
pub fn str_field<'a>(input: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(v) = input.get(*k).and_then(Value::as_str) {
            return Some(v);
        }
    }
    None
}

/// Required text-like argument.
pub fn text(input: &Value) -> Result<String> {
    str_field(input, &["text", "content", "input", "value", "source"])
        .map(ToOwned::to_owned)
        .ok_or_else(|| ToolError::field("text", "missing required text field `text`"))
}

/// Optional text-like argument with default.
pub fn text_or(input: &Value, default: &str) -> String {
    str_field(input, &["text", "content", "input", "value", "source"])
        .unwrap_or(default)
        .to_owned()
}

/// Required integer field.
pub fn u64_field(input: &Value, key: &str) -> Result<u64> {
    input
        .get(key)
        .and_then(Value::as_u64)
        .or_else(|| {
            input
                .get(key)
                .and_then(Value::as_str)
                .and_then(|s| s.trim().parse().ok())
        })
        .ok_or_else(|| ToolError::field(key, format!("missing or invalid integer field `{key}`")))
}

/// Optional integer with default.
pub fn u64_or(input: &Value, key: &str, default: u64) -> u64 {
    input
        .get(key)
        .and_then(Value::as_u64)
        .or_else(|| {
            input
                .get(key)
                .and_then(Value::as_str)
                .and_then(|s| s.trim().parse().ok())
        })
        .unwrap_or(default)
}

/// Optional bool with default.
pub fn bool_or(input: &Value, key: &str, default: bool) -> bool {
    input.get(key).and_then(Value::as_bool).unwrap_or(default)
}

/// Optional f64.
pub fn f64_or(input: &Value, key: &str, default: f64) -> f64 {
    input
        .get(key)
        .and_then(Value::as_f64)
        .or_else(|| {
            input
                .get(key)
                .and_then(Value::as_str)
                .and_then(|s| s.trim().replace(',', ".").parse().ok())
        })
        .unwrap_or(default)
}

/// Read bytes from `file_base64`, `data_uri`, `file`, or `path`.
///
/// Reading local filesystem paths (`"path"`, `"file"`) is denied with
/// [`ErrorCode::NetworkDenied`] unless `opts.allow_fs` is `true`, and checks
/// file metadata size `<= opts.max_output_bytes` before reading.
pub fn bytes(input: &Value, opts: &ExecuteOptions) -> Result<Vec<u8>> {
    if let Some(uri) = input.as_str() {
        return decode_base64(uri);
    }
    if let Some(uri) = str_field(input, &["data_uri", "file_base64", "base64"]) {
        return decode_base64(uri);
    }
    if let Some(path) = str_field(input, &["path", "file"]) {
        if !opts.allow_fs {
            return Err(ToolError::new(
                ErrorCode::NetworkDenied,
                "local filesystem reads are disabled when allow_fs=false",
            ));
        }
        let p = Path::new(path);
        let meta = std::fs::metadata(p).map_err(|_| ToolError::field("path", "file not found"))?;
        if !meta.is_file() {
            return Err(ToolError::field("path", "file not found"));
        }
        if meta.len() > opts.max_output_bytes as u64 {
            return Err(ToolError::new(
                ErrorCode::TooLarge,
                "input file exceeds maximum allowed size",
            ));
        }
        return std::fs::read(p).map_err(|e| {
            ToolError::new(ErrorCode::DecodeError, format!("failed to read file: {e}"))
        });
    }
    Err(ToolError::field(
        "file",
        "provide `file_base64`/`data_uri` or `path`",
    ))
}

/// Read bytes from a named field (`key`, e.g. `"left"` / `"right"`) or companion `path_key`
/// (`"left_path"` / `"right_path"`), enforcing [`ExecuteOptions::allow_fs`].
pub fn bytes_field(
    input: &Value,
    key: &str,
    path_key: Option<&str>,
    opts: &ExecuteOptions,
) -> Result<Vec<u8>> {
    if let Some(v) = input.get(key).filter(|v| !v.is_null()) {
        return bytes(v, opts);
    }
    if let Some(pk) = path_key {
        if let Some(p) = input.get(pk).and_then(Value::as_str) {
            return bytes(&serde_json::json!({ "path": p }), opts);
        }
    }
    Err(ToolError::field(
        key,
        format!("missing file data for `{key}`"),
    ))
}

/// Base64 standard encode.
pub fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Fold Vietnamese (and Latin) diacritics to ASCII.
pub fn fold(input: &str) -> String {
    deunicode::deunicode(input)
}

/// Lowercase + fold + non-alphanumeric to spaces.
pub fn normalize_words(input: &str) -> String {
    fold(input)
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Escape HTML text.
pub fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Split into words using Unicode word boundaries.
pub fn words(input: &str) -> Vec<&str> {
    input.split_whitespace().collect()
}

/// Format an integer with Vietnamese grouping.
pub fn vn_int(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// JSON pointer read used by pipelines.
pub fn pointer<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    value.pointer(path)
}
