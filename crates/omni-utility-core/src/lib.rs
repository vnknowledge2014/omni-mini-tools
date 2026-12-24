//! Core types and the static tool registry for Omni Utility (Infinite Agent Labs).
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::LazyLock;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Maximum number of calls allowed in a batch invocation.
pub const MAX_BATCH_SIZE: usize = 32;

/// Maximum number of steps allowed in a multi-step task pipeline.
pub const MAX_TASK_STEPS: usize = 16;

/// Default maximum JSON output size in bytes (64 MiB).
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

/// Default maximum total artifact size per execution in bytes (64 MiB).
pub const DEFAULT_MAX_ARTIFACT_BYTES: usize = 64 * 1024 * 1024;

/// Default System-1 confidence threshold for direct execution.
pub const DEFAULT_SYSTEM1_THRESHOLD: f64 = 0.75;

/// Sanitize a proposed artifact filename to prevent path traversal and invalid names.
#[must_use]
pub fn sanitize_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() && *c != '\0')
        .collect();
    let tail = cleaned
        .split(['/', '\\'])
        .rfind(|seg| {
            let s = seg.trim();
            !s.is_empty() && s != "." && s != ".."
        })
        .unwrap_or("");
    let mut no_drive = tail.trim();
    let bytes = no_drive.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        no_drive = no_drive[2..].trim_start_matches(['/', '\\', ' ']);
    }
    let sanitized: String = no_drive
        .replace(':', "_")
        .trim_start_matches(['.', ' '])
        .trim()
        .chars()
        .take(180)
        .collect();
    if sanitized.is_empty() || sanitized == "." || sanitized == ".." {
        "artifact.bin".to_owned()
    } else {
        sanitized
    }
}

/// Embedded Omni Utility tool catalog (Infinite Agent Labs).
const REGISTRY_JSON: &str = include_str!("../data/tools.json");

/// One tool's catalog metadata.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ToolMeta {
    /// Tool slug, primary key.
    #[serde(default)]
    pub slug: String,
    /// Vietnamese display name.
    pub name: String,
    /// Primary category slug assigned by the registry.
    pub category: String,
    /// All category slugs in which this tool appears.
    #[serde(default)]
    pub categories: Vec<String>,
    /// Concise product description for Omni Utility CLI and GAP Gateway.
    #[serde(default)]
    pub description: String,
    /// Usage steps for local CLI / GAP execution.
    #[serde(default)]
    pub steps: Vec<String>,
    /// Frequently asked questions for this tool.
    #[serde(default)]
    pub faq: Vec<(String, String)>,
}

/// Artifact produced by a tool.
#[derive(Debug, Clone)]
pub struct Artifact {
    /// Suggested file name.
    pub filename: String,
    /// MIME type.
    pub mime: String,
    /// Raw bytes.
    pub bytes: Vec<u8>,
}

impl Artifact {
    /// Construct an artifact with a sanitized filename.
    #[must_use]
    pub fn new(filename: impl Into<String>, mime: impl Into<String>, bytes: Vec<u8>) -> Self {
        let raw = filename.into();
        Self {
            filename: sanitize_filename(&raw),
            mime: mime.into(),
            bytes,
        }
    }
}

/// Tool result.
#[derive(Debug, Clone)]
pub struct ToolOutput {
    /// Structured JSON result.
    pub result: Value,
    /// Binary artifacts.
    pub artifacts: Vec<Artifact>,
    /// Non-fatal warnings.
    pub warnings: Vec<String>,
}

impl ToolOutput {
    /// JSON-only output.
    #[must_use]
    pub fn json(value: Value) -> Self {
        Self {
            result: value,
            artifacts: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// Text output under `{"text": ...}`.
    #[must_use]
    pub fn text(value: impl Into<String>) -> Self {
        Self::json(serde_json::json!({ "text": value.into() }))
    }

    /// Add a warning.
    #[must_use]
    pub fn with_warning(mut self, message: impl Into<String>) -> Self {
        self.warnings.push(message.into());
        self
    }
}

/// Stable error codes exposed over GAP/HTTP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    /// Bad input.
    InvalidArgument,
    /// Unknown slug/path/field.
    NotFound,
    /// Input or output too large.
    TooLarge,
    /// A limit (batch, pages, depth) was exceeded.
    LimitExceeded,
    /// Decoder rejected the payload.
    DecodeError,
    /// Encoder failed.
    EncodeError,
    /// Format is recognized but unsupported.
    UnsupportedFormat,
    /// Codec is not available in this build.
    UnsupportedCodec,
    /// Network egress denied.
    NetworkDenied,
    /// Any other internal failure.
    Internal,
}

/// Error returned by a handler.
#[derive(Debug, Clone, thiserror::Error, Serialize, Deserialize)]
#[error("{code:?}: {message}")]
pub struct ToolError {
    /// Machine-readable code.
    pub code: ErrorCode,
    /// Human-readable message (sanitized before wire exposure).
    pub message: String,
    /// Optional offending field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// Optional remediation hint.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl ToolError {
    /// Construct an error.
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            field: None,
            hint: None,
        }
    }

    /// Invalid argument.
    #[must_use]
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidArgument, message)
    }

    /// Invalid argument attributed to a field.
    #[must_use]
    pub fn field(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: ErrorCode::InvalidArgument,
            message: message.into(),
            field: Some(field.into()),
            hint: None,
        }
    }

    /// Add a hint.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// Result alias.
pub type Result<T, E = ToolError> = std::result::Result<T, E>;

/// Execution options.
#[derive(Debug, Clone)]
pub struct ExecuteOptions {
    /// Locale for number/date formatting.
    pub locale: String,
    /// Inline artifacts as base64 in JSON.
    pub base64: bool,
    /// Deterministic clock override (RFC 3339 or YYYY-MM-DD).
    pub now: Option<String>,
    /// Maximum result JSON bytes.
    pub max_output_bytes: usize,
    /// Maximum total bytes across all produced artifacts.
    pub max_total_artifact_bytes: usize,
    /// Whether handlers are permitted to read local filesystem paths via `"path"` / `"file"`.
    pub allow_fs: bool,
}

impl Default for ExecuteOptions {
    fn default() -> Self {
        Self {
            locale: "vi-VN".to_owned(),
            base64: false,
            now: None,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
            max_total_artifact_bytes: DEFAULT_MAX_ARTIFACT_BYTES,
            allow_fs: false,
        }
    }
}

impl ExecuteOptions {
    /// Execution options for local CLI invocations where reading caller-specified local files is permitted.
    #[must_use]
    pub fn local_cli() -> Self {
        Self {
            allow_fs: true,
            ..Self::default()
        }
    }
}

/// Resolve the effective UTC timestamp from `opts.now` (RFC 3339 or YYYY-MM-DD), falling back to `Utc::now()`.
#[must_use]
pub fn effective_now_utc(opts: &ExecuteOptions) -> DateTime<Utc> {
    if let Some(raw) = opts.now.as_deref() {
        let trimmed = raw.trim();
        if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
            return dt.with_timezone(&Utc);
        }
        if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
            if let Some(naive_dt) = date.and_hms_opt(0, 0, 0) {
                return DateTime::from_naive_utc_and_offset(naive_dt, Utc);
            }
        }
    }
    Utc::now()
}

static REGISTRY: LazyLock<BTreeMap<String, ToolMeta>> = LazyLock::new(|| {
    let raw: BTreeMap<String, ToolMeta> =
        serde_json::from_str(REGISTRY_JSON).expect("embedded registry is valid");
    raw.into_iter()
        .map(|(slug, mut meta)| {
            meta.slug = slug.clone();
            (slug, meta)
        })
        .collect()
});

fn registry_map() -> &'static BTreeMap<String, ToolMeta> {
    &REGISTRY
}

/// All tools keyed by slug.
#[must_use]
pub fn registry() -> &'static BTreeMap<String, ToolMeta> {
    registry_map()
}

/// Look up a tool.
#[must_use]
pub fn get(slug: &str) -> Option<&'static ToolMeta> {
    registry_map().get(slug)
}

/// Number of tools.
#[must_use]
pub fn len() -> usize {
    registry_map().len()
}

/// Category labels used by the site sidebar.
pub const CATEGORY_LABELS: &[(&str, &str)] = &[
    ("hinh-anh", "Hình ảnh"),
    ("pdf", "PDF"),
    ("du-lieu", "Dữ liệu"),
    ("lap-trinh", "Lập trình"),
    ("van-ban", "Văn bản"),
    ("thiet-ke", "Thiết kế"),
    ("tep", "File"),
    ("tien-ich", "Tiện ích"),
    ("kinh-doanh", "Kinh doanh"),
    ("mang-xa-hoi", "Mạng xã hội"),
    ("da-phuong-tien", "Đa phương tiện"),
    ("bao-mat", "Bảo mật"),
];

/// Human label for a category slug.
#[must_use]
pub fn category_label(slug: &str) -> &'static str {
    CATEGORY_LABELS
        .iter()
        .find(|(s, _)| *s == slug)
        .map_or("Khác", |(_, l)| *l)
}

/// Return `true` when `meta` belongs to `category` (primary category or secondary categories list).
#[must_use]
pub fn matches_category(meta: &ToolMeta, category: &str) -> bool {
    meta.category == category || meta.categories.iter().any(|c| c == category)
}

/// Canonical search hit across the Omni Utility tool registry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    /// Tool slug.
    pub slug: String,
    /// Vietnamese display name.
    pub name: String,
    /// Primary category slug.
    pub category: String,
    /// Short summary description.
    pub description: String,
    /// Deterministic match score.
    pub score: f64,
}

fn fold_search_text(input: &str) -> String {
    deunicode::deunicode(input).to_lowercase()
}

/// Canonical bilingual tool search with Vietnamese diacritic folding.
#[must_use]
pub fn search_tools(query: &str, category: Option<&str>, limit: usize) -> Vec<SearchHit> {
    let q_raw = query.trim().to_lowercase();
    let q_folded = fold_search_text(query);
    let tokens_raw: Vec<&str> = q_raw
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 2)
        .collect();
    let tokens_folded: Vec<String> = q_folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .map(str::to_owned)
        .collect();

    if tokens_raw.is_empty() && tokens_folded.is_empty() {
        return Vec::new();
    }

    let mut hits = Vec::new();
    for (slug, meta) in registry() {
        if let Some(cat) = category {
            if !matches_category(meta, cat) {
                continue;
            }
        }
        let name_raw = meta.name.to_lowercase();
        let name_folded = fold_search_text(&meta.name);
        let desc_folded = fold_search_text(&meta.description);
        let cat_folded = fold_search_text(&meta.category);
        let hay_raw = format!(
            "{name_raw} {} {slug} {}",
            meta.description.to_lowercase(),
            meta.category
        );
        let hay_folded = format!("{name_folded} {desc_folded} {slug} {cat_folded}");

        let mut score = 0.0;
        if slug == &q_raw || slug == &q_folded || name_raw == q_raw || name_folded == q_folded {
            score += 10.0;
        }
        for token in &tokens_folded {
            if name_folded.contains(token.as_str()) {
                score += 4.0;
            }
            if hay_folded.contains(token.as_str()) {
                score += 2.0;
            }
            if slug.contains(token.as_str()) || cat_folded.contains(token.as_str()) {
                score += 2.0;
            }
        }
        for token in &tokens_raw {
            if name_raw.contains(token) {
                score += 1.0;
            }
            if hay_raw.contains(token) {
                score += 0.5;
            }
        }
        if score > 0.0 {
            let short_desc = meta
                .description
                .split(". Miễn phí")
                .next()
                .unwrap_or("")
                .to_owned();
            hits.push(SearchHit {
                slug: slug.clone(),
                name: meta.name.clone(),
                category: meta.category.clone(),
                description: short_desc,
                score,
            });
        }
    }

    hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.slug.cmp(&b.slug))
    });
    hits.truncate(limit.clamp(1, 50));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_has_all_tools() {
        assert_eq!(len(), 522);
        assert!(get("dem-tu").is_some());
        assert!(get("vietqr").is_some());
    }

    #[test]
    fn registry_categories_are_known() {
        for meta in registry().values() {
            assert!(
                CATEGORY_LABELS.iter().any(|(c, _)| *c == meta.category),
                "unknown category {} for {}",
                meta.category,
                meta.slug
            );
            for c in &meta.categories {
                assert!(
                    CATEGORY_LABELS.iter().any(|(x, _)| x == c),
                    "unknown category {c} for {}",
                    meta.slug
                );
            }
        }
    }

    #[test]
    fn faq_pairs_are_pairs() {
        for meta in registry().values() {
            for (q, a) in &meta.faq {
                assert!(!q.is_empty());
                assert!(!a.is_empty());
            }
        }
    }

    #[test]
    fn sanitize_filename_strips_traversal_and_drive() {
        assert_eq!(sanitize_filename("../../.zshrc"), "zshrc");
        assert_eq!(sanitize_filename("/tmp/pwn.png"), "pwn.png");
        assert_eq!(sanitize_filename("C:\\Windows\\evil.exe"), "evil.exe");
        assert_eq!(sanitize_filename("C:drive.txt"), "drive.txt");
        assert_eq!(sanitize_filename(".."), "artifact.bin");
        assert_eq!(sanitize_filename("\0\n  "), "artifact.bin");
        assert_eq!(sanitize_filename("report-2026.pdf"), "report-2026.pdf");
        let art = Artifact::new("../../escape.txt", "text/plain", b"x".to_vec());
        assert_eq!(art.filename, "escape.txt");
    }

    #[test]
    fn matches_category_handles_primary_and_secondary() {
        let vietqr = get("vietqr").expect("vietqr exists");
        assert!(matches_category(vietqr, "tien-ich"));
        assert!(matches_category(vietqr, "kinh-doanh"));
        assert!(!matches_category(vietqr, "pdf"));
    }

    #[test]
    fn search_tools_folds_vietnamese_diacritics() {
        let hits = search_tools("gop pdf", None, 5);
        assert!(hits.iter().any(|h| h.slug == "gop-pdf"));
        let hits_accented = search_tools("đếm từ", Some("van-ban"), 5);
        assert_eq!(
            hits_accented.first().map(|h| h.slug.as_str()),
            Some("dem-tu")
        );
    }

    #[test]
    fn execute_options_defaults_and_effective_now() {
        let default_opts = ExecuteOptions::default();
        assert!(!default_opts.allow_fs);
        assert_eq!(default_opts.max_output_bytes, DEFAULT_MAX_OUTPUT_BYTES);
        assert_eq!(
            default_opts.max_total_artifact_bytes,
            DEFAULT_MAX_ARTIFACT_BYTES
        );
        assert!(ExecuteOptions::local_cli().allow_fs);

        let fixed = ExecuteOptions {
            now: Some("2026-12-15T01:02:03Z".to_owned()),
            ..ExecuteOptions::default()
        };
        assert_eq!(
            effective_now_utc(&fixed).to_rfc3339(),
            "2026-12-15T01:02:03+00:00"
        );
        let date_only = ExecuteOptions {
            now: Some("2026-12-15".to_owned()),
            ..ExecuteOptions::default()
        };
        assert_eq!(
            effective_now_utc(&date_only).format("%Y-%m-%d").to_string(),
            "2026-12-15"
        );
    }
}
