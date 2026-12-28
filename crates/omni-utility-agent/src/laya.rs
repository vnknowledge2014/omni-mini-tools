//! System-1 multi-head decision routing backed by `gap-s1` (`Laya 0.6.0` / `Vega-U`,
//! `@receptron/laya`, `Jev`, `Jev 1.16 LTSafe`, `Gemini Decisions`, and offline `LayaCandle`).
//!
//! Runs a single non-generative batch containing:
//! - `"tool_select"` (`DecisionQuestion::Choice`): top-K candidate tools plus `"__escalate_llm__"`
//! - `"needs_llm"` (`DecisionQuestion::NoulWithCriteria`): whether a multi-step LLM agent is needed
//!
//! All blocking `gap-s1` calls run inside `tokio::task::spawn_blocking`.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use gap_core::error::{ErrorCode, GapError, GapResult};
use gap_core::secret::SecretString;
use gap_s1::{
    AnswerCalibratedMeta, DecisionAnswer, DecisionBatchResponse, DecisionHttpResponse,
    DecisionHttpTransport, DecisionQuestion, GeminiDecisionBackend, GeminiDecisionConfig,
    JevBackend, JevConfig, LayaCandle, LayaServeBackend, LayaServeConfig, MultiHeadDecisionBackend,
    Precision, ReceptronLayaBackend, ReceptronLayaConfig, LAYA_SERVE_MAX_CHOICE_OPTIONS,
    LAYA_SERVE_VEGA_MODEL,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::is_loopback_url;

/// Special option key injected into `"tool_select"` so the decision model can escalate directly.
pub const ESCALATE_LLM_KEY: &str = "__escalate_llm__";

/// Default base URL for native Ollama decision models and `auto` discovery.
pub const DEFAULT_OLLAMA_DECISION_ENDPOINT: &str = "http://127.0.0.1:11434";

/// Default native Ollama decision model identifier when none is specified.
pub const DEFAULT_OLLAMA_DECISION_MODEL: &str = "laya:322m-multilingual-bf16";

/// Default base URL for `laya-serve` and `@receptron/laya`.
pub const DEFAULT_LAYA_SERVE_ENDPOINT: &str = "http://127.0.0.1:8000";

/// Default base URL for TypeSafe AI `Jev` / `Jev 1.16 LTSafe`.
pub const DEFAULT_JEV_ENDPOINT: &str = "https://api.typesafe.ai";

/// Default base URL for Google `Gemini Decisions`.
pub const DEFAULT_GEMINI_ENDPOINT: &str = "https://generativelanguage.googleapis.com";

/// Default per-request decision timeout in milliseconds.
pub const DEFAULT_LAYA_TIMEOUT_MS: u64 = 2_500;

/// Probability threshold on `"needs_llm"` at or above which routing escalates to the LLM.
pub const NEEDS_LLM_ESCALATION_THRESHOLD: f64 = 0.50;

/// Minimum probability gap `p1 - p2` required to trust a System-1 `Choice` head.
pub const S1_MIN_TOP2_MARGIN: f64 = 0.25;

const MAX_HTTPS_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const MAX_OPTION_DESC_CHARS: usize = 200;
const OLLAMA_DISCOVERY_CACHE_TTL: Duration = Duration::from_secs(30);

type OllamaDiscoveryCacheEntry = (String, Instant, Vec<OllamaDecisionModelInfo>);
static OLLAMA_DISCOVERY_CACHE: LazyLock<Mutex<Option<OllamaDiscoveryCacheEntry>>> =
    LazyLock::new(|| Mutex::new(None));

static CANDLE_DEFAULT: LazyLock<LayaCandle> =
    LazyLock::new(|| LayaCandle::calibrated_default(Precision::F32));

/// Metadata for a `capabilities: ["decision"]` model installed on Ollama (`/api/tags`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OllamaDecisionModelInfo {
    /// Full Ollama model tag (e.g. `"laya:322m-multilingual-bf16"`).
    pub name: String,
    /// Optional model family reported under `details.family`.
    pub family: Option<String>,
    /// Optional model size in bytes.
    pub size_bytes: Option<u64>,
    /// Model capabilities reported by Ollama.
    pub capabilities: Vec<String>,
}

/// Normalize an Ollama base URL by stripping trailing `/api/tags`, `/v1/systemone`,
/// `/systemone`, `/systemOne`, or `/v1`.
#[must_use]
pub fn normalize_ollama_base_url(raw: &str) -> String {
    let mut trimmed = raw.trim().trim_end_matches('/').to_owned();
    for suffix in [
        "/api/tags",
        "/v1/systemone",
        "/systemone",
        "/systemOne",
        "/v1",
    ] {
        if let Some(stripped) = trimmed.strip_suffix(suffix) {
            trimmed = stripped.trim_end_matches('/').to_owned();
            break;
        }
    }
    trimmed
}

fn ollama_decision_priority(info: &OllamaDecisionModelInfo) -> (u8, u64, &str) {
    let lower = info.name.to_ascii_lowercase();
    let is_cloud = lower.ends_with(":cloud");
    let family_rank = if is_cloud {
        5
    } else if lower.starts_with("laya:") || lower == "laya" {
        0
    } else if lower.starts_with("kev:") || lower == "kev" {
        1
    } else if lower.starts_with("d3:") || lower == "d3" {
        2
    } else if lower.starts_with("tev1:") || lower == "tev1" {
        3
    } else {
        4
    };
    (
        family_rank,
        info.size_bytes.unwrap_or(u64::MAX),
        info.name.as_str(),
    )
}

/// Parse Ollama `/api/tags` JSON and extract installed `capabilities: ["decision"]` models
/// sorted by readiness priority (`laya:*` < `kev:*` < `d3:*` < `tev1:*` < other local < `:cloud`).
pub fn parse_ollama_tags_decision_models(
    raw_json: &str,
) -> Result<Vec<OllamaDecisionModelInfo>, String> {
    let parsed: Value = serde_json::from_str(raw_json)
        .map_err(|e| format!("invalid Ollama /api/tags JSON: {e}"))?;
    let models = parsed
        .get("models")
        .and_then(Value::as_array)
        .ok_or_else(|| "Ollama /api/tags response missing `models` array".to_owned())?;

    let mut out = Vec::new();
    for entry in models {
        let Some(name) = entry
            .get("name")
            .or_else(|| entry.get("model"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let caps: Vec<String> = entry
            .get("capabilities")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();

        let lower_name = name.to_ascii_lowercase();
        let has_decision_cap = if !caps.is_empty() {
            caps.iter().any(|c| c.eq_ignore_ascii_case("decision"))
        } else {
            lower_name.starts_with("laya:")
                || lower_name.starts_with("kev:")
                || lower_name.starts_with("d3:")
                || lower_name.starts_with("tev1:")
                || lower_name.starts_with("jev:")
        };
        if !has_decision_cap {
            continue;
        }

        let family = entry
            .get("details")
            .and_then(|d| d.get("family"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let size_bytes = entry.get("size").and_then(Value::as_u64);
        out.push(OllamaDecisionModelInfo {
            name: name.to_owned(),
            family,
            size_bytes,
            capabilities: caps,
        });
    }

    out.sort_by(|a, b| ollama_decision_priority(a).cmp(&ollama_decision_priority(b)));
    Ok(out)
}

/// Probe an Ollama endpoint (`/api/tags`) and return installed `decision` models sorted by priority.
///
/// Uses a dedicated `current_thread` Tokio runtime on a helper thread so it works cleanly both
/// inside and outside an active Tokio runtime without adding `reqwest/blocking`.
/// Non-HTTPS non-loopback endpoints are rejected fail-closed.
pub fn discover_ollama_decision_models(
    base_url: &str,
    timeout: Duration,
) -> Result<Vec<OllamaDecisionModelInfo>, String> {
    let base = normalize_ollama_base_url(base_url);
    if base.is_empty() {
        return Err("Ollama base URL is empty".to_owned());
    }
    let parsed_url =
        reqwest::Url::parse(&base).map_err(|e| format!("invalid Ollama base URL `{base}`: {e}"))?;
    let is_loopback = is_loopback_url(&base);
    match parsed_url.scheme() {
        "https" => {}
        "http" if is_loopback => {}
        other => {
            return Err(format!(
                "refusing Ollama discovery over insecure scheme `{other}` for non-loopback host"
            ));
        }
    }
    let tags_url = format!("{base}/api/tags");
    let timeout = timeout.max(Duration::from_millis(200));

    let body = std::thread::spawn(move || -> Result<String, String> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("failed to build discovery runtime: {e}"))?;
        rt.block_on(async move {
            let mut builder = reqwest::Client::builder().timeout(timeout);
            if is_loopback {
                builder = builder.no_proxy();
            }
            let client = builder
                .build()
                .map_err(|e| format!("failed to build HTTP client: {e}"))?;
            let resp = client
                .get(&tags_url)
                .send()
                .await
                .map_err(|e| format!("Ollama /api/tags request failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("Ollama /api/tags returned HTTP {}", resp.status()));
            }
            resp.text()
                .await
                .map_err(|e| format!("failed to read Ollama /api/tags body: {e}"))
        })
    })
    .join()
    .map_err(|_| "Ollama discovery worker panicked".to_owned())??;

    parse_ollama_tags_decision_models(&body)
}

fn resolve_auto_ollama_model(endpoint: &str, timeout: Duration) -> Result<String, String> {
    let base = normalize_ollama_base_url(endpoint);
    if base.is_empty() {
        return Err("Ollama auto-discovery endpoint is empty".to_owned());
    }
    {
        let guard = OLLAMA_DISCOVERY_CACHE
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if let Some((cached_base, cached_at, models)) = guard.as_ref() {
            if cached_base == &base && cached_at.elapsed() < OLLAMA_DISCOVERY_CACHE_TTL {
                return models
                    .first()
                    .map(|m| m.name.clone())
                    .ok_or_else(|| "no local Ollama decision model discovered".to_owned());
            }
        }
    }
    let models = discover_ollama_decision_models(&base, timeout)?;
    let chosen = models.first().map(|m| m.name.clone());
    {
        let mut guard = OLLAMA_DISCOVERY_CACHE
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        *guard = Some((base, Instant::now(), models));
    }
    chosen.ok_or_else(|| "no local Ollama decision model discovered".to_owned())
}

/// Compute the probability margin `p1 - p2` between the top two finite probabilities in a `Choice` head.
#[must_use]
pub fn compute_top2_margin(probabilities: &[(String, f32)]) -> Option<f64> {
    let mut vals: Vec<f32> = probabilities
        .iter()
        .map(|(_, p)| *p)
        .filter(|p| p.is_finite())
        .collect();
    if vals.len() < 2 {
        return None;
    }
    vals.sort_by(|a, b| b.total_cmp(a));
    Some(f64::from((vals[0] - vals[1]).clamp(0.0, 1.0)))
}

fn is_conformal_abstained(meta: Option<&AnswerCalibratedMeta>, is_primary_choice: bool) -> bool {
    let Some(m) = meta else {
        return false;
    };
    if m.abstain == Some(true)
        || m.low_confidence == Some(true)
        || m.route.as_deref() == Some("review")
        || m.abstention.as_deref() == Some("abstained")
    {
        return true;
    }
    // Intentionally ignore `m.unbound` per ADR-054.
    if is_primary_choice && m.prediction_set.len() > 1 {
        return true;
    }
    false
}

/// Supported System-1 decision backends backed by `gap-s1`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayaDecisionProvider {
    /// Disable System-1 decision model calls (default).
    #[default]
    Disabled,
    /// Auto-discover local Ollama `capabilities: ["decision"]` models (`POST /v1/systemone`).
    Auto,
    /// Native Ollama decision model (`POST /v1/systemone`, e.g. `laya:322m-multilingual-bf16`).
    Ollama,
    /// Official `laya-serve` (`v0.6.0` / `Vega-U`, `POST /v1/systemone`).
    LayaServe,
    /// `@receptron/laya` ONNX HTTP bridge (`POST /systemOne`).
    ReceptronLaya,
    /// TypeSafe AI `Jev` (`jev-latest`, `POST /v1/systemone`).
    Jev,
    /// TypeSafe AI `Jev 1.16.0 LTSafe` (`POST /v1/systemone`).
    JevLts,
    /// Google `Gemini Decision 2` (`POST /v1beta/decisions`).
    GeminiDecisions,
    /// Google `Gemini Decision 1` (`POST /v1beta/decisions`).
    GeminiDecision1,
    /// Offline in-process `LayaCandle` calibrated checkpoint (zero network).
    LayaCandle,
}

impl LayaDecisionProvider {
    /// Return `true` when `raw` is a recognized provider name or alias (including empty/disabled).
    #[must_use]
    pub fn is_known_str(raw: &str) -> bool {
        matches!(
            raw.trim().to_ascii_lowercase().as_str(),
            "" | "disabled"
                | "none"
                | "off"
                | "auto"
                | "ollama"
                | "ollama_decision"
                | "ollama-decision"
                | "laya_serve"
                | "laya-serve"
                | "laya"
                | "laya_v06"
                | "laya-v06"
                | "laya_vega"
                | "laya-vega"
                | "vega"
                | "receptron_laya"
                | "receptron-laya"
                | "jev"
                | "jev_lts"
                | "jev-lts"
                | "jev_1_16"
                | "jev-1-16"
                | "jev_ltsafe"
                | "jev-ltsafe"
                | "gemini_decisions"
                | "gemini-decisions"
                | "gemini_decision_2"
                | "gemini-decision-2"
                | "gemini_decision_1"
                | "gemini-decision-1"
                | "laya_candle"
                | "laya-candle"
                | "candle"
                | "in_process"
                | "in-process"
        )
    }

    /// Parse a provider name or alias from configuration or environment.
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            "ollama" | "ollama_decision" | "ollama-decision" => Self::Ollama,
            "laya_serve" | "laya-serve" | "laya" | "laya_v06" | "laya-v06" | "laya_vega"
            | "laya-vega" | "vega" => Self::LayaServe,
            "receptron_laya" | "receptron-laya" => Self::ReceptronLaya,
            "jev" => Self::Jev,
            "jev_lts" | "jev-lts" | "jev_1_16" | "jev-1-16" | "jev_ltsafe" | "jev-ltsafe" => {
                Self::JevLts
            }
            "gemini_decisions" | "gemini-decisions" | "gemini_decision_2" | "gemini-decision-2" => {
                Self::GeminiDecisions
            }
            "gemini_decision_1" | "gemini-decision-1" => Self::GeminiDecision1,
            "laya_candle" | "laya-candle" | "candle" | "in_process" | "in-process" => {
                Self::LayaCandle
            }
            "disabled" | "none" | "off" | "" => Self::Disabled,
            _ => Self::Disabled,
        }
    }

    /// Canonical snake_case identifier for this provider.
    #[must_use]
    pub const fn canonical_name(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Auto => "auto",
            Self::Ollama => "ollama",
            Self::LayaServe => "laya_serve",
            Self::ReceptronLaya => "receptron_laya",
            Self::Jev => "jev",
            Self::JevLts => "jev_lts",
            Self::GeminiDecisions => "gemini_decisions",
            Self::GeminiDecision1 => "gemini_decision_1",
            Self::LayaCandle => "laya_candle",
        }
    }

    /// Default endpoint URL for HTTP providers (empty for `Disabled` and `LayaCandle`).
    #[must_use]
    pub const fn default_endpoint(self) -> &'static str {
        match self {
            Self::Auto | Self::Ollama => DEFAULT_OLLAMA_DECISION_ENDPOINT,
            Self::LayaServe | Self::ReceptronLaya => DEFAULT_LAYA_SERVE_ENDPOINT,
            Self::Jev | Self::JevLts => DEFAULT_JEV_ENDPOINT,
            Self::GeminiDecisions | Self::GeminiDecision1 => DEFAULT_GEMINI_ENDPOINT,
            Self::Disabled | Self::LayaCandle => "",
        }
    }
}

/// Configuration for [`LayaDecisionRouter`].
#[derive(Clone)]
pub struct LayaDecisionConfig {
    /// Active decision provider (`Disabled` by default).
    pub provider: LayaDecisionProvider,
    /// Base URL or full decision endpoint URL for HTTP backends.
    pub endpoint: String,
    /// Optional model selector override (e.g. `"vega"` for `Vega-U`).
    pub model: Option<String>,
    /// Optional API credential (redacted in [`fmt::Debug`]).
    pub api_key: Option<String>,
    /// Optional server-side conformal abstention threshold in `[0.0, 1.0]`.
    pub min_confidence: Option<f64>,
    /// Optional server-side token budget override (`64..=131_072`).
    pub max_len: Option<usize>,
    /// Request timeout in milliseconds (default `2500`).
    pub timeout_ms: u64,
    /// Allow loopback/private HTTP targets (auto-enabled for loopback endpoints or env `"1"`).
    pub allow_loopback: bool,
}

impl fmt::Debug for LayaDecisionConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LayaDecisionConfig")
            .field("provider", &self.provider)
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .field("min_confidence", &self.min_confidence)
            .field("max_len", &self.max_len)
            .field("timeout_ms", &self.timeout_ms)
            .field("allow_loopback", &self.allow_loopback)
            .finish()
    }
}

impl Default for LayaDecisionConfig {
    fn default() -> Self {
        Self {
            provider: LayaDecisionProvider::Disabled,
            endpoint: String::new(),
            model: None,
            api_key: None,
            min_confidence: None,
            max_len: None,
            timeout_ms: DEFAULT_LAYA_TIMEOUT_MS,
            allow_loopback: false,
        }
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

impl LayaDecisionConfig {
    /// Load decision configuration from `OMNI_UTILITY_*` environment variables,
    /// falling back to `providers.toml` / `providers.yaml` `[system1]` defaults when unset.
    #[must_use]
    pub fn from_env() -> Self {
        let file_s1 = crate::providers::load_providers_file(None)
            .ok()
            .flatten()
            .and_then(|f| f.system1);

        let raw_provider = non_empty_env("OMNI_UTILITY_S1_DECISION_PROVIDER")
            .or_else(|| {
                file_s1
                    .as_ref()
                    .and_then(|s| s.decision_provider.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        let raw_alias = raw_provider.to_ascii_lowercase();
        let provider = LayaDecisionProvider::parse(&raw_alias);

        let endpoint = non_empty_env("OMNI_UTILITY_LAYA_ENDPOINT")
            .or_else(|| non_empty_env("OMNI_UTILITY_S1_DECISION_ENDPOINT"))
            .or_else(|| {
                file_s1
                    .as_ref()
                    .and_then(|s| s.decision_endpoint.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| provider.default_endpoint().to_owned());

        let model = non_empty_env("OMNI_UTILITY_LAYA_MODEL")
            .or_else(|| non_empty_env("OMNI_UTILITY_S1_DECISION_MODEL"))
            .or_else(|| {
                file_s1
                    .as_ref()
                    .and_then(|s| s.decision_model.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .or_else(|| {
                if matches!(raw_alias.as_str(), "vega" | "laya_vega" | "laya-vega") {
                    Some(LAYA_SERVE_VEGA_MODEL.to_owned())
                } else {
                    None
                }
            });

        let api_key = non_empty_env("OMNI_UTILITY_LAYA_API_KEY")
            .or_else(|| non_empty_env("LAYA_API_KEY"))
            .or_else(|| non_empty_env("OMNI_UTILITY_S1_DECISION_API_KEY"))
            .or_else(|| {
                if matches!(
                    provider,
                    LayaDecisionProvider::GeminiDecisions | LayaDecisionProvider::GeminiDecision1
                ) {
                    non_empty_env("GEMINI_API_KEY")
                } else {
                    None
                }
            });

        let min_confidence = non_empty_env("OMNI_UTILITY_LAYA_MIN_CONFIDENCE")
            .and_then(|v| v.parse::<f64>().ok())
            .or_else(|| file_s1.as_ref().and_then(|s| s.decision_min_confidence))
            .filter(|v| v.is_finite() && (0.0..=1.0).contains(v));

        let max_len = non_empty_env("OMNI_UTILITY_LAYA_MAX_LEN")
            .and_then(|v| v.parse::<usize>().ok())
            .or_else(|| file_s1.as_ref().and_then(|s| s.decision_max_len))
            .filter(|v| (64..=131_072).contains(v));

        let timeout_ms = non_empty_env("OMNI_UTILITY_LAYA_TIMEOUT_MS")
            .and_then(|v| v.parse::<u64>().ok())
            .or_else(|| file_s1.as_ref().and_then(|s| s.decision_timeout_ms))
            .filter(|&v| v > 0)
            .unwrap_or(DEFAULT_LAYA_TIMEOUT_MS);

        let allow_loopback = is_loopback_url(&endpoint)
            || non_empty_env("OMNI_UTILITY_LAYA_ALLOW_LOOPBACK").is_some_and(|v| v == "1");

        Self {
            provider,
            endpoint,
            model,
            api_key,
            min_confidence,
            max_len,
            timeout_ms,
            allow_loopback,
        }
    }
}

/// Candidate tool passed to [`LayaDecisionRouter::route_candidates`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayaCandidate {
    /// Tool slug (e.g. `"word-counter"`).
    pub slug: String,
    /// Human-readable Vietnamese tool name.
    pub label: String,
    /// Concise tool description.
    pub description: String,
    /// Upstream lexical/semantic retrieval score hint.
    pub score_hint: f64,
}

/// Outcome of a single-pass System-1 decision evaluation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayaRouteOutcome {
    /// Canonical provider name (`laya_serve`, `laya_candle`, ...).
    pub backend: String,
    /// Model identifier echoed or resolved by the backend.
    pub model: String,
    /// Chosen tool slug, or `None` when escalated/abstained.
    pub selected_slug: Option<String>,
    /// Calibrated confidence for `"tool_select"` in `[0, 1]`.
    pub confidence: f64,
    /// True when the query must escalate to a multi-step LLM agent.
    pub escalate_to_llm: bool,
    /// Probability from the `"needs_llm"` Noul head in `[0, 1]`.
    pub needs_llm_prob: f64,
    /// Probability margin `p1 - p2` between the top two options of `"tool_select"`.
    #[serde(default)]
    pub top2_margin: Option<f64>,
    /// True when upstream conformal abstention fired on `"tool_select"` or `"needs_llm"`.
    #[serde(default)]
    pub conformal_abstained: bool,
    /// True when upstream conformal abstention fired.
    pub abstained: bool,
    /// Optional upstream routing hint (e.g. `"auto"` or `"review"`).
    pub route_hint: Option<String>,
    /// Human-readable rationale for selection or escalation.
    pub reason: String,
    /// Per-option probabilities returned for `"tool_select"`.
    pub probabilities: Vec<(String, f32)>,
}

/// Router wrapper executing zero-generative-token `gap-s1` batches off the async runtime.
#[derive(Debug, Clone)]
pub struct LayaDecisionRouter {
    config: LayaDecisionConfig,
}

impl LayaDecisionRouter {
    /// Construct a router with explicit config.
    #[must_use]
    pub fn new(config: LayaDecisionConfig) -> Self {
        Self { config }
    }

    /// Construct a router from environment variables.
    #[must_use]
    pub fn from_env() -> Self {
        Self::new(LayaDecisionConfig::from_env())
    }

    /// Borrow the active configuration.
    #[must_use]
    pub const fn config(&self) -> &LayaDecisionConfig {
        &self.config
    }

    /// Evaluate top-K candidate tools plus `"__escalate_llm__"` and `"needs_llm"` in one pass.
    pub async fn route_candidates(
        &self,
        query: &str,
        candidates: &[LayaCandidate],
    ) -> Result<LayaRouteOutcome, String> {
        if self.config.provider == LayaDecisionProvider::Disabled {
            return Err("Laya decision provider is disabled".to_owned());
        }
        if candidates.is_empty() {
            return Ok(LayaRouteOutcome {
                backend: self.config.provider.canonical_name().to_owned(),
                model: self
                    .config
                    .model
                    .clone()
                    .unwrap_or_else(|| self.config.provider.canonical_name().to_owned()),
                selected_slug: None,
                confidence: 0.0,
                escalate_to_llm: true,
                needs_llm_prob: 1.0,
                abstained: true,
                conformal_abstained: true,
                top2_margin: None,
                route_hint: Some("review".to_owned()),
                reason: "no candidate tools available".to_owned(),
                probabilities: Vec::new(),
            });
        }

        let max_tools = LAYA_SERVE_MAX_CHOICE_OPTIONS.saturating_sub(1);
        let mut seen = HashSet::new();
        let mut criteria = Vec::with_capacity(candidates.len().min(max_tools) + 1);
        let mut valid_slugs = HashSet::new();
        for c in candidates {
            if criteria.len() >= max_tools {
                break;
            }
            if c.slug.trim().is_empty()
                || c.slug == ESCALATE_LLM_KEY
                || !seen.insert(c.slug.clone())
            {
                continue;
            }
            let desc = clip_chars(c.description.trim(), MAX_OPTION_DESC_CHARS);
            let label = c.label.trim();
            let text = if desc.is_empty() {
                label.to_owned()
            } else if label.is_empty() {
                desc
            } else {
                format!("{label}: {desc}")
            };
            valid_slugs.insert(c.slug.clone());
            criteria.push((c.slug.clone(), text));
        }
        if criteria.is_empty() {
            return Ok(LayaRouteOutcome {
                backend: self.config.provider.canonical_name().to_owned(),
                model: self
                    .config
                    .model
                    .clone()
                    .unwrap_or_else(|| self.config.provider.canonical_name().to_owned()),
                selected_slug: None,
                confidence: 0.0,
                escalate_to_llm: true,
                needs_llm_prob: 1.0,
                abstained: true,
                conformal_abstained: true,
                top2_margin: None,
                route_hint: Some("review".to_owned()),
                reason: "no valid candidate tools available".to_owned(),
                probabilities: Vec::new(),
            });
        }
        criteria.push((
            ESCALATE_LLM_KEY.to_owned(),
            "Query is multi-step, ambiguous, missing structured parameters, or needs an LLM agent"
                .to_owned(),
        ));

        let mut questions = BTreeMap::new();
        questions.insert(
            "tool_select".to_owned(),
            DecisionQuestion::Choice {
                instructions: "Select the single tool that best fulfills the user request, or choose __escalate_llm__ if an LLM agent is required.".to_owned(),
                criteria,
            },
        );
        questions.insert(
            "needs_llm".to_owned(),
            DecisionQuestion::noul_with_criteria(
                "Does this user request require a multi-step LLM agent rather than a single deterministic tool call?",
                "The request is multi-step, ambiguous, open-ended, missing structured parameters, or requires reasoning or synthesis by an LLM agent.",
                "The request maps cleanly to a single deterministic utility tool call.",
            ),
        );

        let state = json!({ "query": query }).to_string();
        let config = self.config.clone();
        let resp =
            tokio::task::spawn_blocking(move || evaluate_batch_sync(&config, &state, &questions))
                .await
                .map_err(|e| format!("decision task join error: {e}"))??;

        let Some(DecisionAnswer::Choice {
            choice,
            probabilities,
            confidence,
        }) = resp.answers.get("tool_select")
        else {
            return Err("decision response missing `choice` answer for `tool_select`".to_owned());
        };

        let needs_llm_prob = match resp.answers.get("needs_llm") {
            Some(DecisionAnswer::Noul { noul, .. }) => f64::from(noul.clamp(0.0, 1.0)),
            _ => 0.0,
        };

        let meta = resp.answer_meta.get("tool_select");
        let noul_meta = resp.answer_meta.get("needs_llm");
        let conformal_abstained =
            is_conformal_abstained(meta, true) || is_conformal_abstained(noul_meta, false);
        let route_hint = meta.and_then(|m| m.route.clone());
        let top2_margin = compute_top2_margin(probabilities);
        let low_margin = top2_margin.is_some_and(|m| m < S1_MIN_TOP2_MARGIN);
        let picked_escalate = choice == ESCALATE_LLM_KEY;
        let unknown_choice = !picked_escalate && !valid_slugs.contains(choice);
        let high_needs_llm = needs_llm_prob >= NEEDS_LLM_ESCALATION_THRESHOLD;

        let escalate_to_llm = conformal_abstained
            || picked_escalate
            || unknown_choice
            || high_needs_llm
            || low_margin;
        let conf_f64 = f64::from(confidence.clamp(0.0, 1.0));
        let model = resp.routing_model.unwrap_or(resp.model);

        let reason = if escalate_to_llm {
            let mut triggers = Vec::new();
            if conformal_abstained {
                if meta.is_some_and(|m| m.prediction_set.len() > 1) {
                    triggers.push("prediction_set>1".to_owned());
                } else if meta.is_some_and(|m| m.low_confidence == Some(true))
                    || noul_meta.is_some_and(|m| m.low_confidence == Some(true))
                {
                    triggers.push("low_confidence".to_owned());
                } else if route_hint.as_deref() == Some("review") {
                    triggers.push("route=review".to_owned());
                } else {
                    triggers.push("conformal abstention".to_owned());
                }
            }
            if low_margin {
                if let Some(m) = top2_margin {
                    triggers.push(format!("top2_margin={m:.3}<{S1_MIN_TOP2_MARGIN:.2}"));
                }
            }
            if picked_escalate {
                triggers.push(format!("selected {ESCALATE_LLM_KEY}"));
            }
            if unknown_choice {
                triggers.push(format!("unknown choice `{choice}`"));
            }
            if high_needs_llm {
                triggers.push(format!(
                    "needs_llm={needs_llm_prob:.3}>={NEEDS_LLM_ESCALATION_THRESHOLD:.2}"
                ));
            }
            triggers.join(", ")
        } else {
            format!("selected {choice} (conf={conf_f64:.3}, needs_llm={needs_llm_prob:.3})")
        };

        Ok(LayaRouteOutcome {
            backend: self.config.provider.canonical_name().to_owned(),
            model,
            selected_slug: (!escalate_to_llm).then(|| choice.clone()),
            confidence: conf_f64,
            escalate_to_llm,
            needs_llm_prob,
            top2_margin,
            conformal_abstained,
            abstained: conformal_abstained,
            route_hint,
            reason,
            probabilities: probabilities.clone(),
        })
    }

    /// Rerank up to 12 hybrid candidate tools in a single `Score` batch (`c0..c11`)
    /// and return the top `top_k` `(orig_idx, expected_score)` pairs sorted descending.
    pub async fn rerank_candidates(
        &self,
        query: &str,
        candidates: &[LayaCandidate],
        top_k: usize,
    ) -> Result<Vec<(usize, f64)>, String> {
        if self.config.provider == LayaDecisionProvider::Disabled {
            return Err("Laya decision provider is disabled".to_owned());
        }
        if candidates.is_empty() {
            return Ok(Vec::new());
        }
        let mut questions = BTreeMap::new();
        let count = candidates.len().min(12);
        for (idx, c) in candidates.iter().take(count).enumerate() {
            let desc = clip_chars(c.description.trim(), MAX_OPTION_DESC_CHARS);
            questions.insert(
                format!("c{idx}"),
                DecisionQuestion::Score {
                    instructions: format!(
                        "Relevance of Omni Utility tool `{}` ({}: {}) for the user request.",
                        c.slug,
                        c.label.trim(),
                        desc
                    ),
                    criteria: vec![
                        "Irrelevant".to_owned(),
                        "Weak".to_owned(),
                        "Possible".to_owned(),
                        "Relevant".to_owned(),
                        "Exact Match".to_owned(),
                    ],
                },
            );
        }

        let state = json!({ "query": query }).to_string();
        let config = self.config.clone();
        let resp =
            tokio::task::spawn_blocking(move || evaluate_batch_sync(&config, &state, &questions))
                .await
                .map_err(|e| format!("decision rerank join error: {e}"))??;

        let mut scored = Vec::with_capacity(count);
        for idx in 0..count {
            if let Some(DecisionAnswer::Score { score, .. }) = resp.answers.get(&format!("c{idx}"))
            {
                scored.push((idx, f64::from(*score)));
            }
        }
        if scored.is_empty() {
            return Err("decision rerank response contained no score answers".to_owned());
        }
        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scored.truncate(top_k.clamp(1, 5));
        Ok(scored)
    }

    /// Execute a minimal live 2-option `Choice` ping and return `(backend, model, latency_ms)`.
    pub async fn probe_live(&self) -> Result<(String, String, u64), String> {
        if self.config.provider == LayaDecisionProvider::Disabled {
            return Err("Laya decision provider is disabled".to_owned());
        }
        let mut questions = BTreeMap::new();
        questions.insert(
            "ping".to_owned(),
            DecisionQuestion::Choice {
                instructions: "Select the matching utility tool.".to_owned(),
                criteria: vec![
                    (
                        "word-counter".to_owned(),
                        "Count words and characters in text".to_owned(),
                    ),
                    (
                        "merge-pdf".to_owned(),
                        "Merge multiple PDF files together".to_owned(),
                    ),
                ],
            },
        );
        let config = self.config.clone();
        let backend_name = config.provider.canonical_name().to_owned();
        let started = Instant::now();
        let resp = tokio::task::spawn_blocking(move || {
            evaluate_batch_sync(&config, r#"{"query":"count words"}"#, &questions)
        })
        .await
        .map_err(|e| format!("decision probe join error: {e}"))??;
        let latency_ms = started.elapsed().as_millis() as u64;
        let model = resp.routing_model.unwrap_or(resp.model);
        Ok((backend_name, model, latency_ms))
    }

    /// Evaluate a custom `Choice` question via the configured HTTP provider or offline `LayaCandle`.
    pub async fn evaluate_custom_question(
        &self,
        state: &str,
        instructions: &str,
        options: &[(String, String)],
    ) -> Result<Value, String> {
        if self.config.provider == LayaDecisionProvider::Disabled {
            return Err("Laya decision provider is disabled".to_owned());
        }
        if options.len() < 2 {
            return Err("custom decision question requires at least 2 options".to_owned());
        }
        if options.len() > LAYA_SERVE_MAX_CHOICE_OPTIONS {
            return Err(format!(
                "custom decision question exceeds max {LAYA_SERVE_MAX_CHOICE_OPTIONS} options (got {})",
                options.len()
            ));
        }

        let mut questions = BTreeMap::new();
        questions.insert(
            "decision".to_owned(),
            DecisionQuestion::Choice {
                instructions: instructions.to_owned(),
                criteria: options.to_vec(),
            },
        );

        let config = self.config.clone();
        let state_owned = state.to_owned();
        let resp = tokio::task::spawn_blocking(move || {
            evaluate_batch_sync(&config, &state_owned, &questions)
        })
        .await
        .map_err(|e| format!("decision task join error: {e}"))??;

        let Some(DecisionAnswer::Choice {
            choice,
            probabilities,
            confidence,
        }) = resp.answers.get("decision")
        else {
            return Err("decision response missing `choice` answer for `decision`".to_owned());
        };

        let meta_json = resp.answer_meta.get("decision").map(meta_to_json);
        let probs_json: Vec<Value> = probabilities
            .iter()
            .map(|(k, p)| json!({ "key": k, "probability": p }))
            .collect();

        Ok(json!({
            "backend": self.config.provider.canonical_name(),
            "model": resp.model,
            "routing_model": resp.routing_model,
            "choice": choice,
            "confidence": f64::from(confidence.clamp(0.0, 1.0)),
            "probabilities": probs_json,
            "meta": meta_json,
            "usage": {
                "input_tokens": resp.input_tokens,
                "output_tokens": resp.output_tokens,
                "truncated": resp.truncated,
                "state_tokens_dropped": resp.state_tokens_dropped,
            }
        }))
    }
}

fn meta_to_json(meta: &AnswerCalibratedMeta) -> Value {
    json!({
        "prediction_set": meta.prediction_set,
        "abstain": meta.abstain,
        "unbound": meta.unbound,
        "route": meta.route,
        "route_reason": meta.route_reason,
        "low_confidence": meta.low_confidence,
        "abstention": meta.abstention,
        "abstention_threshold": meta.abstention_threshold,
    })
}

fn clip_chars(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((idx, _)) => format!("{}…", &text[..idx]),
        None => text.to_owned(),
    }
}

fn evaluate_batch_sync(
    config: &LayaDecisionConfig,
    state: &str,
    questions: &BTreeMap<String, DecisionQuestion>,
) -> Result<DecisionBatchResponse, String> {
    let timeout = Duration::from_millis(config.timeout_ms.max(1));
    let endpoint = if config.endpoint.trim().is_empty() {
        config.provider.default_endpoint()
    } else {
        config.endpoint.trim()
    };
    let is_https = endpoint.to_ascii_lowercase().starts_with("https://");
    let secret_key = config.api_key.clone().map(SecretString::new);
    let model_override = config
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let res = match config.provider {
        LayaDecisionProvider::Disabled => {
            return Err("Laya decision provider is disabled".to_owned());
        }
        LayaDecisionProvider::Ollama => {
            let base = normalize_ollama_base_url(endpoint);
            let mut cfg = if config.allow_loopback {
                JevConfig::loopback(base, secret_key)
            } else {
                JevConfig::strict(base, secret_key)
            };
            cfg.io_timeout = timeout;
            cfg.model = model_override
                .unwrap_or(DEFAULT_OLLAMA_DECISION_MODEL)
                .to_owned();
            if is_https {
                cfg.transport = Arc::new(ReqwestDecisionTransport::new(config.allow_loopback));
            }
            JevBackend::new(cfg).evaluate_batch(state, questions, timeout)
        }
        LayaDecisionProvider::Auto => {
            let base = normalize_ollama_base_url(endpoint);
            let chosen_model = match model_override {
                Some(m) => m.to_owned(),
                None => resolve_auto_ollama_model(&base, timeout)?,
            };
            let mut cfg = if config.allow_loopback {
                JevConfig::loopback(base, secret_key)
            } else {
                JevConfig::strict(base, secret_key)
            };
            cfg.io_timeout = timeout;
            cfg.model = chosen_model;
            if is_https {
                cfg.transport = Arc::new(ReqwestDecisionTransport::new(config.allow_loopback));
            }
            JevBackend::new(cfg).evaluate_batch(state, questions, timeout)
        }
        LayaDecisionProvider::LayaServe => {
            let mut cfg = if config.allow_loopback {
                LayaServeConfig::loopback(endpoint, secret_key)
            } else {
                LayaServeConfig::strict(endpoint, secret_key)
            }
            .with_min_confidence(config.min_confidence)
            .with_max_len(config.max_len);
            cfg.io_timeout = timeout;
            if let Some(m) = model_override {
                cfg = cfg.with_model(m);
            }
            if is_https {
                cfg.transport = Arc::new(ReqwestDecisionTransport::new(config.allow_loopback));
            }
            LayaServeBackend::new(cfg).evaluate_batch(state, questions, timeout)
        }
        LayaDecisionProvider::ReceptronLaya => {
            let mut cfg = if config.allow_loopback {
                ReceptronLayaConfig::loopback(endpoint)
            } else {
                ReceptronLayaConfig::strict(endpoint)
            };
            cfg.io_timeout = timeout;
            if let Some(m) = model_override {
                cfg.model = m.to_owned();
            }
            if is_https {
                cfg.transport = Arc::new(ReqwestDecisionTransport::new(config.allow_loopback));
            }
            ReceptronLayaBackend::new(cfg).evaluate_batch(state, questions, timeout)
        }
        LayaDecisionProvider::Jev => {
            let mut cfg = if config.allow_loopback {
                JevConfig::loopback(endpoint, secret_key)
            } else {
                JevConfig::strict(endpoint, secret_key)
            };
            cfg.io_timeout = timeout;
            if let Some(m) = model_override {
                cfg.model = m.to_owned();
            }
            if is_https {
                cfg.transport = Arc::new(ReqwestDecisionTransport::new(config.allow_loopback));
            }
            JevBackend::new(cfg).evaluate_batch(state, questions, timeout)
        }
        LayaDecisionProvider::JevLts => {
            let mut cfg = if config.allow_loopback {
                JevConfig::loopback_lts(endpoint, secret_key)
            } else {
                JevConfig::strict_lts(endpoint, secret_key)
            };
            cfg.io_timeout = timeout;
            if let Some(m) = model_override {
                cfg.model = m.to_owned();
            }
            if is_https {
                cfg.transport = Arc::new(ReqwestDecisionTransport::new(config.allow_loopback));
            }
            JevBackend::new(cfg).evaluate_batch(state, questions, timeout)
        }
        LayaDecisionProvider::GeminiDecisions => {
            let mut cfg = if config.allow_loopback {
                GeminiDecisionConfig::loopback_v2(endpoint, secret_key)
            } else {
                GeminiDecisionConfig::strict_v2(endpoint, secret_key)
            };
            cfg.io_timeout = timeout;
            if let Some(m) = model_override {
                cfg.model = m.to_owned();
            }
            if is_https {
                cfg.transport = Arc::new(ReqwestDecisionTransport::new(config.allow_loopback));
            }
            GeminiDecisionBackend::new(cfg).evaluate_batch(state, questions, timeout)
        }
        LayaDecisionProvider::GeminiDecision1 => {
            let mut cfg = if config.allow_loopback {
                GeminiDecisionConfig::loopback(endpoint, secret_key)
            } else {
                GeminiDecisionConfig::strict(endpoint, secret_key)
            };
            cfg.io_timeout = timeout;
            if let Some(m) = model_override {
                cfg.model = m.to_owned();
            }
            if is_https {
                cfg.transport = Arc::new(ReqwestDecisionTransport::new(config.allow_loopback));
            }
            GeminiDecisionBackend::new(cfg).evaluate_batch(state, questions, timeout)
        }
        LayaDecisionProvider::LayaCandle => {
            MultiHeadDecisionBackend::evaluate_batch(&*CANDLE_DEFAULT, state, questions, timeout)
        }
    };

    res.map_err(|e| {
        let msg = e.to_string();
        match config.api_key.as_deref().filter(|k| !k.is_empty()) {
            Some(secret) => msg.replace(secret, "[REDACTED]"),
            None => msg,
        }
    })
}

/// `reqwest` (`rustls-tls`) transport for `https://` decision endpoints (`Jev`, `Gemini`, remote
/// `laya-serve`) so TLS root verification works without manual `TlsClientConfig` plumbing.
#[derive(Debug, Clone)]
struct ReqwestDecisionTransport {
    allow_loopback: bool,
}

impl ReqwestDecisionTransport {
    const fn new(allow_loopback: bool) -> Self {
        Self { allow_loopback }
    }
}

fn is_disallowed_egress_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            let cgnat = octets[0] == 100 && (64..=127).contains(&octets[1]);
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
                || cgnat
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_disallowed_egress_ip(IpAddr::V4(mapped));
            }
            let seg0 = v6.segments()[0];
            let unique_local = (seg0 & 0xfe00) == 0xfc00;
            let link_local = (seg0 & 0xffc0) == 0xfe80;
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || unique_local
                || link_local
        }
    }
}

fn validate_https_target(url: &reqwest::Url, allow_loopback: bool) -> GapResult<()> {
    if url.scheme() != "https" {
        return Err(GapError::new(
            ErrorCode::ValidationError,
            "ReqwestDecisionTransport only supports https:// URLs",
        ));
    }
    if allow_loopback {
        return Ok(());
    }
    let Some(host) = url.host_str() else {
        return Err(GapError::new(
            ErrorCode::ValidationError,
            "decision endpoint URL is missing host",
        ));
    };
    let port = url.port_or_known_default().unwrap_or(443);
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_disallowed_egress_ip(ip) {
            return Err(GapError::new(
                ErrorCode::DiscoveryDegraded,
                "decision endpoint IP blocked by strict egress policy",
            ));
        }
        return Ok(());
    }
    let addrs = (host, port).to_socket_addrs().map_err(|e| {
        GapError::new(
            ErrorCode::DiscoveryDegraded,
            format!("decision endpoint DNS resolution failed: {e}"),
        )
    })?;
    let mut saw_any = false;
    for addr in addrs {
        saw_any = true;
        if is_disallowed_egress_ip(addr.ip()) {
            return Err(GapError::new(
                ErrorCode::DiscoveryDegraded,
                "decision endpoint resolved IP blocked by strict egress policy",
            ));
        }
    }
    if !saw_any {
        return Err(GapError::new(
            ErrorCode::DiscoveryDegraded,
            "decision endpoint DNS returned no addresses",
        ));
    }
    Ok(())
}

impl DecisionHttpTransport for ReqwestDecisionTransport {
    fn post_json(
        &self,
        url: &str,
        extra_headers: &[(&str, &str)],
        json_body: &str,
        timeout: Duration,
    ) -> GapResult<DecisionHttpResponse> {
        let parsed = reqwest::Url::parse(url.trim()).map_err(|e| {
            GapError::new(
                ErrorCode::ValidationError,
                format!("invalid decision endpoint URL: {e}"),
            )
        })?;
        validate_https_target(&parsed, self.allow_loopback)?;

        for &(name, val) in extra_headers {
            if name.contains(['\r', '\n']) || val.contains(['\r', '\n']) {
                return Err(GapError::new(
                    ErrorCode::ValidationError,
                    format!("header `{name}` contains forbidden newline control characters"),
                ));
            }
        }

        let headers_owned: Vec<(String, String)> = extra_headers
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        let body_owned = json_body.to_owned();
        let effective_timeout = timeout.max(Duration::from_millis(1));
        let allow_loopback = self.allow_loopback;

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| {
                GapError::new(
                    ErrorCode::DiscoveryDegraded,
                    format!("failed to build HTTPS decision runtime: {e}"),
                )
            })?;

        rt.block_on(async move {
            let mut builder = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(effective_timeout);
            if allow_loopback {
                builder = builder.no_proxy();
            }
            let client = builder.build().map_err(|e| {
                GapError::new(
                    ErrorCode::DiscoveryDegraded,
                    format!("failed to build HTTPS decision client: {e}"),
                )
            })?;
            let mut req = client
                .post(parsed)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .header(reqwest::header::ACCEPT, "application/json")
                .body(body_owned);
            for (k, v) in &headers_owned {
                req = req.header(k.as_str(), v.as_str());
            }
            let mut resp = req.send().await.map_err(|e| {
                GapError::new(
                    ErrorCode::DiscoveryDegraded,
                    format!("decision HTTPS request failed: {e}"),
                )
            })?;
            let status_code = resp.status().as_u16();
            let mut bytes = Vec::new();
            while let Some(chunk) = resp.chunk().await.map_err(|e| {
                GapError::new(
                    ErrorCode::DiscoveryDegraded,
                    format!("decision HTTPS read failed: {e}"),
                )
            })? {
                if bytes.len().saturating_add(chunk.len()) > MAX_HTTPS_RESPONSE_BYTES {
                    return Err(GapError::new(
                        ErrorCode::DiscoveryDegraded,
                        format!(
                            "decision provider response_too_large: exceeds {MAX_HTTPS_RESPONSE_BYTES} bytes"
                        ),
                    ));
                }
                bytes.extend_from_slice(&chunk);
            }
            let body = String::from_utf8(bytes).map_err(|_| {
                GapError::new(
                    ErrorCode::DiscoveryDegraded,
                    "decision provider HTTP response body is not valid UTF-8",
                )
            })?;
            Ok(DecisionHttpResponse { status_code, body })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    pub(crate) struct MockLayaServer {
        pub(crate) base_url: String,
        pub(crate) requests: Arc<AtomicUsize>,
        stop: Arc<AtomicBool>,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl Drop for MockLayaServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            let _ = std::net::TcpStream::connect(self.base_url.trim_start_matches("http://"));
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    pub(crate) fn spawn_mock_laya_server<F>(handler: F) -> MockLayaServer
    where
        F: Fn(&str, &Value) -> Value + Send + Sync + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock laya server");
        listener.set_nonblocking(true).expect("nonblocking");
        let addr = listener.local_addr().expect("local addr");
        let requests = Arc::new(AtomicUsize::new(0));
        let req_count = Arc::clone(&requests);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);

        let handle = std::thread::spawn(move || {
            while !stop_flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        if stop_flag.load(Ordering::SeqCst) {
                            break;
                        }
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut buf = Vec::new();
                        let mut chunk = [0u8; 4096];
                        let header_end;
                        loop {
                            match stream.read(&mut chunk) {
                                Ok(0) | Err(_) => {
                                    header_end = None;
                                    break;
                                }
                                Ok(n) => {
                                    buf.extend_from_slice(&chunk[..n]);
                                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                                    {
                                        header_end = Some(pos + 4);
                                        break;
                                    }
                                }
                            }
                        }
                        let Some(h_end) = header_end else {
                            continue;
                        };
                        let headers = String::from_utf8_lossy(&buf[..h_end]).into_owned();
                        let path = headers
                            .lines()
                            .next()
                            .unwrap_or("")
                            .split_whitespace()
                            .nth(1)
                            .unwrap_or("/")
                            .to_owned();
                        let content_len = headers
                            .lines()
                            .find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                if k.trim().eq_ignore_ascii_case("content-length") {
                                    v.trim().parse::<usize>().ok()
                                } else {
                                    None
                                }
                            })
                            .unwrap_or(0);
                        while buf.len() < h_end + content_len {
                            match stream.read(&mut chunk) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                            }
                        }
                        let body_bytes = &buf[h_end..buf.len().min(h_end + content_len)];
                        let body_json: Value =
                            serde_json::from_slice(body_bytes).unwrap_or(Value::Null);
                        req_count.fetch_add(1, Ordering::SeqCst);
                        let resp_json = handler(&path, &body_json);
                        let resp_body = serde_json::to_vec(&resp_json).unwrap_or_default();
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            resp_body.len()
                        );
                        let _ = stream.write_all(resp.as_bytes());
                        let _ = stream.write_all(&resp_body);
                        let _ = stream.flush();
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        MockLayaServer {
            base_url: format!("http://{addr}"),
            requests,
            stop,
            handle: Some(handle),
        }
    }

    fn sample_candidates() -> Vec<LayaCandidate> {
        vec![
            LayaCandidate {
                slug: "word-counter".to_owned(),
                label: "Word Counter".to_owned(),
                description: "Count words, characters, and lines in text".to_owned(),
                score_hint: 0.62,
            },
            LayaCandidate {
                slug: "merge-pdf".to_owned(),
                label: "Merge PDF".to_owned(),
                description: "Combine multiple PDF files into one".to_owned(),
                score_hint: 0.21,
            },
        ]
    }

    #[test]
    fn provider_parse_and_canonical_names() {
        for alias in [
            "laya_serve",
            "laya",
            "laya_v06",
            "laya_vega",
            "vega",
            "LAYA-VEGA",
        ] {
            assert_eq!(
                LayaDecisionProvider::parse(alias),
                LayaDecisionProvider::LayaServe
            );
        }
        assert_eq!(
            LayaDecisionProvider::parse("receptron_laya"),
            LayaDecisionProvider::ReceptronLaya
        );
        assert_eq!(
            LayaDecisionProvider::parse("jev"),
            LayaDecisionProvider::Jev
        );
        for alias in ["jev_lts", "jev_1_16", "jev_ltsafe"] {
            assert_eq!(
                LayaDecisionProvider::parse(alias),
                LayaDecisionProvider::JevLts
            );
        }
        for alias in ["gemini_decisions", "gemini_decision_2"] {
            assert_eq!(
                LayaDecisionProvider::parse(alias),
                LayaDecisionProvider::GeminiDecisions
            );
        }
        assert_eq!(
            LayaDecisionProvider::parse("gemini_decision_1"),
            LayaDecisionProvider::GeminiDecision1
        );
        for alias in ["laya_candle", "candle", "in_process"] {
            assert_eq!(
                LayaDecisionProvider::parse(alias),
                LayaDecisionProvider::LayaCandle
            );
        }
        for alias in ["disabled", "none", "off", "unknown"] {
            assert_eq!(
                LayaDecisionProvider::parse(alias),
                LayaDecisionProvider::Disabled
            );
        }
        assert_eq!(LayaDecisionProvider::JevLts.canonical_name(), "jev_lts");
    }

    #[test]
    fn debug_redacts_api_key() {
        let secret = "laya-super-secret-canary-9988";
        let cfg = LayaDecisionConfig {
            provider: LayaDecisionProvider::LayaServe,
            endpoint: "http://127.0.0.1:8000".to_owned(),
            model: Some("vega".to_owned()),
            api_key: Some(secret.to_owned()),
            allow_loopback: true,
            ..LayaDecisionConfig::default()
        };
        let rendered = format!("{cfg:?}");
        assert!(!rendered.contains(secret));
        assert!(rendered.contains("[REDACTED]"));
    }

    #[tokio::test]
    async fn route_candidates_high_confidence_selects_tool() {
        let server = spawn_mock_laya_server(|path, body| {
            assert_eq!(path, "/v1/systemone");
            assert_eq!(body["model"], "vega");
            assert!(
                body["questions"]["tool_select"]["criteria"][ESCALATE_LLM_KEY].is_string(),
                "must include __escalate_llm__ option"
            );
            json!({
                "model": "nandakishorm/vega-U",
                "routing": { "model": "vega" },
                "answers": {
                    "tool_select": {
                        "type": "choice",
                        "choice": "word-counter",
                        "answer_confidence": 0.93,
                        "probabilities": {
                            "word-counter": 0.93,
                            "merge-pdf": 0.04,
                            "__escalate_llm__": 0.03
                        },
                        "abstain": false,
                        "route": "auto",
                        "abstention": "passed",
                        "prediction_set": ["word-counter"]
                    },
                    "needs_llm": {
                        "type": "noul",
                        "noul": 0.12
                    }
                },
                "usage": { "input_tokens": 64, "output_tokens": 0 }
            })
        });

        let router = LayaDecisionRouter::new(LayaDecisionConfig {
            provider: LayaDecisionProvider::LayaServe,
            endpoint: server.base_url.clone(),
            model: Some("vega".to_owned()),
            allow_loopback: true,
            ..LayaDecisionConfig::default()
        });

        let out = router
            .route_candidates("count words in the paragraph", &sample_candidates())
            .await
            .expect("route ok");
        assert_eq!(out.backend, "laya_serve");
        assert_eq!(out.model, "vega");
        assert_eq!(out.selected_slug.as_deref(), Some("word-counter"));
        assert!(!out.escalate_to_llm);
        assert!(!out.abstained);
        assert_eq!(out.route_hint.as_deref(), Some("auto"));
        assert!((out.needs_llm_prob - 0.12).abs() < 1e-4);
        assert!((out.confidence - 0.93).abs() < 1e-4);
        assert_eq!(server.requests.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn route_candidates_escalates_on_abstain_review_needs_llm_and_sentinel() {
        // 1. Conformal abstention + route=review
        let abstain_server = spawn_mock_laya_server(|_, _| {
            json!({
                "model": "nandakishorm/vega-U",
                "answers": {
                    "tool_select": {
                        "type": "choice",
                        "choice": "word-counter",
                        "answer_confidence": 0.51,
                        "probabilities": {
                            "word-counter": 0.51,
                            "merge-pdf": 0.29,
                            "__escalate_llm__": 0.20
                        },
                        "abstain": true,
                        "route": "review",
                        "abstention": "abstained"
                    },
                    "needs_llm": { "type": "noul", "noul": 0.25 }
                },
                "usage": { "input_tokens": 50, "output_tokens": 0 }
            })
        });
        let router_abs = LayaDecisionRouter::new(LayaDecisionConfig {
            provider: LayaDecisionProvider::LayaServe,
            endpoint: abstain_server.base_url.clone(),
            allow_loopback: true,
            ..LayaDecisionConfig::default()
        });
        let out_abs = router_abs
            .route_candidates("ambiguous request", &sample_candidates())
            .await
            .expect("abstain ok");
        assert!(out_abs.escalate_to_llm);
        assert!(out_abs.abstained);
        assert_eq!(out_abs.route_hint.as_deref(), Some("review"));
        assert!(out_abs.selected_slug.is_none());

        // 2. High needs_llm probability (0.88)
        let noul_server = spawn_mock_laya_server(|_, _| {
            json!({
                "model": "nandakishorm/vega-U",
                "answers": {
                    "tool_select": {
                        "type": "choice",
                        "choice": "word-counter",
                        "answer_confidence": 0.89,
                        "probabilities": {
                            "word-counter": 0.89,
                            "merge-pdf": 0.06,
                            "__escalate_llm__": 0.05
                        },
                        "abstain": false,
                        "route": "auto"
                    },
                    "needs_llm": { "type": "noul", "noul": 0.88 }
                }
            })
        });
        let router_noul = LayaDecisionRouter::new(LayaDecisionConfig {
            provider: LayaDecisionProvider::LayaServe,
            endpoint: noul_server.base_url.clone(),
            allow_loopback: true,
            ..LayaDecisionConfig::default()
        });
        let out_noul = router_noul
            .route_candidates("write a plan and summarize", &sample_candidates())
            .await
            .expect("noul ok");
        assert!(out_noul.escalate_to_llm);
        assert!(out_noul.selected_slug.is_none());
        assert!((out_noul.needs_llm_prob - 0.88).abs() < 1e-4);

        // 3. Direct __escalate_llm__ choice selection
        let sentinel_server = spawn_mock_laya_server(|_, _| {
            json!({
                "model": "nandakishorm/vega-U",
                "answers": {
                    "tool_select": {
                        "type": "choice",
                        "choice": "__escalate_llm__",
                        "answer_confidence": 0.82,
                        "probabilities": {
                            "word-counter": 0.10,
                            "merge-pdf": 0.08,
                            "__escalate_llm__": 0.82
                        },
                        "abstain": false,
                        "route": "auto"
                    },
                    "needs_llm": { "type": "noul", "noul": 0.20 }
                }
            })
        });
        let router_sent = LayaDecisionRouter::new(LayaDecisionConfig {
            provider: LayaDecisionProvider::LayaServe,
            endpoint: sentinel_server.base_url.clone(),
            allow_loopback: true,
            ..LayaDecisionConfig::default()
        });
        let out_sent = router_sent
            .route_candidates("do a multi step workflow", &sample_candidates())
            .await
            .expect("sentinel ok");
        assert!(out_sent.escalate_to_llm);
        assert!(out_sent.selected_slug.is_none());
    }

    #[tokio::test]
    async fn laya_candle_offline_route_and_custom_question() {
        let router = LayaDecisionRouter::new(LayaDecisionConfig {
            provider: LayaDecisionProvider::LayaCandle,
            ..LayaDecisionConfig::default()
        });

        let routed = router
            .route_candidates("count words in paragraph", &sample_candidates())
            .await
            .expect("candle route ok");
        assert_eq!(routed.backend, "laya_candle");
        assert!(!routed.model.is_empty());
        assert_eq!(routed.probabilities.len(), 3);
        assert!(routed.confidence >= 0.0 && routed.confidence <= 1.0);
        assert!(routed.needs_llm_prob >= 0.0 && routed.needs_llm_prob <= 1.0);

        let custom = router
            .evaluate_custom_question(
                "user asked to merge three pdf files",
                "Pick the best category",
                &[
                    ("pdf".to_owned(), "PDF utilities".to_owned()),
                    ("text".to_owned(), "Text utilities".to_owned()),
                ],
            )
            .await
            .expect("candle custom question ok");
        assert_eq!(custom["backend"], "laya_candle");
        assert!(matches!(
            custom["choice"].as_str(),
            Some("pdf") | Some("text")
        ));
        assert_eq!(custom["usage"]["output_tokens"], 0);
    }

    #[tokio::test]
    async fn unreachable_endpoint_returns_error_for_fail_open() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
        let port = listener.local_addr().expect("addr").port();
        drop(listener);

        let router = LayaDecisionRouter::new(LayaDecisionConfig {
            provider: LayaDecisionProvider::LayaServe,
            endpoint: format!("http://127.0.0.1:{port}"),
            timeout_ms: 400,
            allow_loopback: true,
            ..LayaDecisionConfig::default()
        });
        assert!(router
            .route_candidates("count words", &sample_candidates())
            .await
            .is_err());
    }

    #[test]
    fn ollama_tags_discovery_filters_decision_and_sorts_priority() {
        let payload = r#"{
          "models": [
            {"name": "llama3:latest", "size": 4000000000, "details": {"family": "llama"}, "capabilities": ["completion", "tools"]},
            {"name": "clef:27b-cloud", "size": 320, "details": {"family": ""}, "capabilities": ["decision", "vision"]},
            {"name": "d3:2b-q8_0", "size": 3223742935, "details": {"family": "qwen35"}, "capabilities": ["decision", "vision"]},
            {"name": "kev:0.8b-q8_0", "size": 812429182, "details": {"family": "qwen35"}, "capabilities": ["decision"]},
            {"name": "laya:322m-multilingual-bf16", "size": 658415141, "details": {"family": "modern-bert"}, "capabilities": ["decision"]}
          ]
        }"#;
        let found = parse_ollama_tags_decision_models(payload).expect("valid tags JSON");
        let names: Vec<&str> = found.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "laya:322m-multilingual-bf16",
                "kev:0.8b-q8_0",
                "d3:2b-q8_0",
                "clef:27b-cloud",
            ]
        );
        assert!(LayaDecisionProvider::is_known_str("ollama"));
        assert!(LayaDecisionProvider::is_known_str("auto"));
        assert!(!LayaDecisionProvider::is_known_str("bogus_backend"));
    }

    #[tokio::test]
    async fn ollama_auto_discovery_rerank_probe_and_selective_guards() {
        let server = spawn_mock_laya_server(|path, body| {
            if path == "/api/tags" {
                return json!({
                    "models": [
                        {"name": "kev:0.8b-q8_0", "size": 800, "capabilities": ["decision"]},
                        {"name": "laya:322m-multilingual-bf16", "size": 600, "capabilities": ["decision"]}
                    ]
                });
            }
            assert_eq!(path, "/v1/systemone");
            if body["questions"].get("ping").is_some() {
                return json!({
                    "model": body["model"],
                    "answers": {
                        "ping": {
                            "type": "choice",
                            "choice": "word-counter",
                            "answer_confidence": 0.95,
                            "probabilities": {"word-counter": 0.95, "merge-pdf": 0.05}
                        }
                    }
                });
            }
            if body["questions"].get("c0").is_some() {
                return json!({
                    "model": body["model"],
                    "answers": {
                        "c0": {"type": "score", "score": 1.2},
                        "c1": {"type": "score", "score": 4.6}
                    }
                });
            }
            json!({
                "model": body["model"],
                "answers": {
                    "tool_select": {
                        "type": "choice",
                        "choice": "word-counter",
                        "answer_confidence": 0.91,
                        "probabilities": {
                            "word-counter": 0.91,
                            "merge-pdf": 0.05,
                            "__escalate_llm__": 0.04
                        },
                        "abstain": false,
                        "route": "auto"
                    },
                    "needs_llm": {"type": "noul", "noul": 0.15}
                }
            })
        });

        let auto_router = LayaDecisionRouter::new(LayaDecisionConfig {
            provider: LayaDecisionProvider::Auto,
            endpoint: server.base_url.clone(),
            allow_loopback: true,
            ..LayaDecisionConfig::default()
        });
        let routed = auto_router
            .route_candidates("count words", &sample_candidates())
            .await
            .expect("auto route succeeds");
        assert_eq!(routed.backend, "auto");
        assert_eq!(routed.model, "laya:322m-multilingual-bf16");
        assert!(!routed.escalate_to_llm);

        let reranked = auto_router
            .rerank_candidates("merge pdf files", &sample_candidates(), 2)
            .await
            .expect("rerank succeeds");
        assert_eq!(reranked[0].0, 1);
        assert!(reranked[0].1 > reranked[1].1);

        let (backend, model, _ms) = auto_router.probe_live().await.expect("probe succeeds");
        assert_eq!(backend, "auto");
        assert_eq!(model, "laya:322m-multilingual-bf16");

        // Tight margin (< 0.25) escalates.
        let margin_server = spawn_mock_laya_server(|_, _| {
            json!({
                "model": "vega",
                "answers": {
                    "tool_select": {
                        "type": "choice",
                        "choice": "word-counter",
                        "answer_confidence": 0.55,
                        "probabilities": {
                            "word-counter": 0.55,
                            "merge-pdf": 0.40,
                            "__escalate_llm__": 0.05
                        },
                        "abstain": false,
                        "route": "auto"
                    },
                    "needs_llm": {"type": "noul", "noul": 0.10}
                }
            })
        });
        let m_out = LayaDecisionRouter::new(LayaDecisionConfig {
            provider: LayaDecisionProvider::LayaServe,
            endpoint: margin_server.base_url.clone(),
            allow_loopback: true,
            ..LayaDecisionConfig::default()
        })
        .route_candidates("ambiguous", &sample_candidates())
        .await
        .expect("margin ok");
        assert!(m_out.escalate_to_llm);
        assert!(m_out.reason.contains("top2_margin"));

        // prediction_set.len() > 1 and needs_llm >= 0.50 escalate.
        let pset_server = spawn_mock_laya_server(|_, _| {
            json!({
                "model": "vega",
                "answers": {
                    "tool_select": {
                        "type": "choice",
                        "choice": "word-counter",
                        "answer_confidence": 0.90,
                        "probabilities": {
                            "word-counter": 0.90,
                            "merge-pdf": 0.06,
                            "__escalate_llm__": 0.04
                        },
                        "prediction_set": ["word-counter", "merge-pdf"],
                        "low_confidence": true,
                        "abstain": false,
                        "route": "auto"
                    },
                    "needs_llm": {"type": "noul", "noul": 0.52}
                }
            })
        });
        let p_out = LayaDecisionRouter::new(LayaDecisionConfig {
            provider: LayaDecisionProvider::LayaServe,
            endpoint: pset_server.base_url.clone(),
            allow_loopback: true,
            ..LayaDecisionConfig::default()
        })
        .route_candidates("ambiguous set", &sample_candidates())
        .await
        .expect("pset ok");
        assert!(p_out.escalate_to_llm);
        assert!(p_out.conformal_abstained);
        assert!(p_out.reason.contains("prediction_set>1"));
        assert!(p_out.reason.contains("needs_llm=0.520>=0.50"));
    }
}
