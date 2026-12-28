//! Multi-provider LLM chat adapters, presets, config file loader, and fallback chain.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::{is_loopback_url, tool_definitions};

const DEFAULT_AZURE_API_VERSION: &str = "2024-10-21";

static LLM_HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .unwrap_or_default()
});

static LLM_LOOPBACK_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .unwrap_or_default()
});

fn llm_client_for(url: &str) -> &'static reqwest::Client {
    if is_loopback_url(url) {
        &LLM_LOOPBACK_CLIENT
    } else {
        &LLM_HTTP_CLIENT
    }
}

/// Chat message used by all providers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    /// `system`, `user`, `assistant`, `tool`.
    pub role: String,
    /// Text content.
    #[serde(default)]
    pub content: String,
    /// Tool calls requested by the assistant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Value>,
    /// Tool name / call ID for `role = "tool"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

/// Wire protocol family used to serialize requests and parse responses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireProtocol {
    /// Native Ollama `/api/chat`.
    Ollama,
    /// OpenAI-compatible `/chat/completions`.
    OpenAiCompatible,
    /// Anthropic Messages `/messages`.
    Anthropic,
    /// Google Gemini native `generateContent`.
    Gemini,
}

impl WireProtocol {
    /// Canonical snake_case protocol name.
    #[must_use]
    pub const fn canonical_name(self) -> &'static str {
        match self {
            Self::Ollama => "ollama",
            Self::OpenAiCompatible => "openai_compatible",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
        }
    }
}

/// Supported LLM chat providers and gateways.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    /// Local Ollama `/api/chat`.
    OllamaLocal,
    /// Hosted Ollama Cloud `/api/chat`.
    OllamaCloud,
    /// OpenAI or generic OpenAI-compatible `/chat/completions`.
    OpenAi,
    /// Anthropic Messages `/messages`.
    Anthropic,
    /// Google Gemini native `generateContent`.
    Gemini,
    /// OpenRouter gateway (OpenAI-compatible).
    OpenRouter,
    /// LiteLLM proxy (OpenAI-compatible).
    LiteLlm,
    /// 9Router gateway (OpenAI-compatible).
    NineRouter,
    /// Cloudflare AI Gateway (OpenAI-compatible).
    CloudflareGateway,
    /// Vercel AI Gateway (OpenAI-compatible).
    VercelGateway,
    /// Azure OpenAI (`api-key` header + `api-version` query parameter).
    AzureOpenAi,
    /// Groq Cloud (OpenAI-compatible).
    Groq,
    /// DeepSeek API (OpenAI-compatible).
    DeepSeek,
    /// Mistral AI API (OpenAI-compatible).
    Mistral,
    /// xAI Grok API (OpenAI-compatible).
    XAi,
    /// Together AI (OpenAI-compatible).
    Together,
    /// Fireworks AI (OpenAI-compatible).
    Fireworks,
    /// Local vLLM server (OpenAI-compatible).
    Vllm,
    /// Local LM Studio server (OpenAI-compatible).
    LmStudio,
    /// Local llama.cpp server (OpenAI-compatible).
    LlamaCpp,
}

impl ProviderKind {
    /// All supported provider kinds in canonical preset order.
    pub const ALL: &[Self] = &[
        Self::OllamaLocal,
        Self::OllamaCloud,
        Self::OpenAi,
        Self::Anthropic,
        Self::Gemini,
        Self::OpenRouter,
        Self::LiteLlm,
        Self::NineRouter,
        Self::CloudflareGateway,
        Self::VercelGateway,
        Self::AzureOpenAi,
        Self::Groq,
        Self::DeepSeek,
        Self::Mistral,
        Self::XAi,
        Self::Together,
        Self::Fireworks,
        Self::Vllm,
        Self::LmStudio,
        Self::LlamaCpp,
    ];

    /// Parse a configured provider kind or alias string.
    pub fn parse(kind: &str) -> Result<Self, String> {
        match kind.trim().to_ascii_lowercase().as_str() {
            "ollama" | "ollama-local" | "ollama_local" => Ok(Self::OllamaLocal),
            "ollama-cloud" | "ollama_cloud" | "ollama-cloud-api" => Ok(Self::OllamaCloud),
            "openai" | "openai-compatible" | "openai_compatible" | "custom" => Ok(Self::OpenAi),
            "anthropic" | "claude" => Ok(Self::Anthropic),
            "gemini" | "google" | "google-gemini" => Ok(Self::Gemini),
            "openrouter" => Ok(Self::OpenRouter),
            "litellm" => Ok(Self::LiteLlm),
            "9router" | "ninerouter" => Ok(Self::NineRouter),
            "cloudflare" | "cf-gateway" | "cloudflare-ai-gateway" => Ok(Self::CloudflareGateway),
            "vercel" | "vercel-ai-gateway" => Ok(Self::VercelGateway),
            "azure" | "azure-openai" => Ok(Self::AzureOpenAi),
            "groq" => Ok(Self::Groq),
            "deepseek" => Ok(Self::DeepSeek),
            "mistral" => Ok(Self::Mistral),
            "xai" | "grok" => Ok(Self::XAi),
            "together" => Ok(Self::Together),
            "fireworks" => Ok(Self::Fireworks),
            "vllm" => Ok(Self::Vllm),
            "lmstudio" | "lm-studio" => Ok(Self::LmStudio),
            "llamacpp" | "llama.cpp" | "llama-cpp" => Ok(Self::LlamaCpp),
            other => Err(format!("unsupported provider: {other}")),
        }
    }

    /// Return `true` when this provider uses Ollama's `/api/chat` wire format.
    #[must_use]
    pub const fn is_ollama(self) -> bool {
        matches!(self, Self::OllamaLocal | Self::OllamaCloud)
    }

    /// Return the wire protocol used by this provider.
    #[must_use]
    pub const fn wire_protocol(self) -> WireProtocol {
        match self {
            Self::OllamaLocal | Self::OllamaCloud => WireProtocol::Ollama,
            Self::Anthropic => WireProtocol::Anthropic,
            Self::Gemini => WireProtocol::Gemini,
            Self::OpenAi
            | Self::OpenRouter
            | Self::LiteLlm
            | Self::NineRouter
            | Self::CloudflareGateway
            | Self::VercelGateway
            | Self::AzureOpenAi
            | Self::Groq
            | Self::DeepSeek
            | Self::Mistral
            | Self::XAi
            | Self::Together
            | Self::Fireworks
            | Self::Vllm
            | Self::LmStudio
            | Self::LlamaCpp => WireProtocol::OpenAiCompatible,
        }
    }

    /// Return the canonical provider id string.
    #[must_use]
    pub const fn canonical_name(self) -> &'static str {
        match self {
            Self::OllamaLocal => "ollama",
            Self::OllamaCloud => "ollama-cloud",
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
            Self::OpenRouter => "openrouter",
            Self::LiteLlm => "litellm",
            Self::NineRouter => "9router",
            Self::CloudflareGateway => "cloudflare",
            Self::VercelGateway => "vercel",
            Self::AzureOpenAi => "azure-openai",
            Self::Groq => "groq",
            Self::DeepSeek => "deepseek",
            Self::Mistral => "mistral",
            Self::XAi => "xai",
            Self::Together => "together",
            Self::Fireworks => "fireworks",
            Self::Vllm => "vllm",
            Self::LmStudio => "lmstudio",
            Self::LlamaCpp => "llamacpp",
        }
    }
}

/// Metadata describing a built-in provider preset.
#[derive(Debug, Clone, Serialize)]
pub struct ProviderPreset {
    /// Canonical provider id.
    pub id: &'static str,
    /// Accepted alias strings for [`ProviderKind::parse`].
    pub aliases: &'static [&'static str],
    /// Human-readable label.
    pub label: &'static str,
    /// Wire protocol family.
    pub wire_protocol: WireProtocol,
    /// Default API base URL.
    pub default_base_url: &'static str,
    /// Default model id.
    pub default_model: &'static str,
    /// Environment variables checked in priority order for the API key.
    pub api_key_envs: &'static [&'static str],
    /// Environment variable for overriding the base URL.
    pub base_url_env: &'static str,
    /// Environment variable for overriding the default model.
    pub model_env: &'static str,
    /// Whether the remote service normally requires an API key.
    pub requires_api_key: bool,
    /// Deployment category: `"local"`, `"cloud"`, or `"gateway"`.
    pub category: &'static str,
}

fn preset_for(kind: ProviderKind) -> ProviderPreset {
    match kind {
        ProviderKind::OllamaLocal => ProviderPreset {
            id: "ollama",
            aliases: &["ollama", "ollama-local", "ollama_local"],
            label: "Ollama Local",
            wire_protocol: WireProtocol::Ollama,
            default_base_url: "http://127.0.0.1:11434",
            default_model: "gemma4:31b-cloud",
            api_key_envs: &["OMNI_UTILITY_OLLAMA_API_KEY"],
            base_url_env: "OMNI_UTILITY_OLLAMA_URL",
            model_env: "OMNI_UTILITY_OLLAMA_MODEL",
            requires_api_key: false,
            category: "local",
        },
        ProviderKind::OllamaCloud => ProviderPreset {
            id: "ollama-cloud",
            aliases: &["ollama-cloud", "ollama_cloud", "ollama-cloud-api"],
            label: "Ollama Cloud",
            wire_protocol: WireProtocol::Ollama,
            default_base_url: "https://ollama.com",
            default_model: "gemma4:31b-cloud",
            api_key_envs: &["OMNI_UTILITY_OLLAMA_CLOUD_API_KEY", "OLLAMA_API_KEY"],
            base_url_env: "OMNI_UTILITY_OLLAMA_CLOUD_URL",
            model_env: "OMNI_UTILITY_OLLAMA_CLOUD_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::OpenAi => ProviderPreset {
            id: "openai",
            aliases: &["openai", "openai-compatible", "openai_compatible", "custom"],
            label: "OpenAI / OpenAI-Compatible",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "https://api.openai.com/v1",
            default_model: "gpt-4.1-mini",
            api_key_envs: &["OMNI_UTILITY_OPENAI_API_KEY", "OPENAI_API_KEY"],
            base_url_env: "OMNI_UTILITY_OPENAI_BASE_URL",
            model_env: "OMNI_UTILITY_OPENAI_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::Anthropic => ProviderPreset {
            id: "anthropic",
            aliases: &["anthropic", "claude"],
            label: "Anthropic Claude",
            wire_protocol: WireProtocol::Anthropic,
            default_base_url: "https://api.anthropic.com/v1",
            default_model: "claude-sonnet-4-5",
            api_key_envs: &["OMNI_UTILITY_ANTHROPIC_API_KEY", "ANTHROPIC_API_KEY"],
            base_url_env: "OMNI_UTILITY_ANTHROPIC_BASE_URL",
            model_env: "OMNI_UTILITY_ANTHROPIC_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::Gemini => ProviderPreset {
            id: "gemini",
            aliases: &["gemini", "google", "google-gemini"],
            label: "Google Gemini",
            wire_protocol: WireProtocol::Gemini,
            default_base_url: "https://generativelanguage.googleapis.com/v1beta",
            default_model: "gemini-2.5-flash",
            api_key_envs: &[
                "OMNI_UTILITY_GEMINI_API_KEY",
                "GEMINI_API_KEY",
                "GOOGLE_API_KEY",
            ],
            base_url_env: "OMNI_UTILITY_GEMINI_BASE_URL",
            model_env: "OMNI_UTILITY_GEMINI_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::OpenRouter => ProviderPreset {
            id: "openrouter",
            aliases: &["openrouter"],
            label: "OpenRouter",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "https://openrouter.ai/api/v1",
            default_model: "google/gemini-2.5-flash",
            api_key_envs: &["OMNI_UTILITY_OPENROUTER_API_KEY", "OPENROUTER_API_KEY"],
            base_url_env: "OMNI_UTILITY_OPENROUTER_BASE_URL",
            model_env: "OMNI_UTILITY_OPENROUTER_MODEL",
            requires_api_key: true,
            category: "gateway",
        },
        ProviderKind::LiteLlm => ProviderPreset {
            id: "litellm",
            aliases: &["litellm"],
            label: "LiteLLM Proxy",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "http://127.0.0.1:4000/v1",
            default_model: "gpt-4.1-mini",
            api_key_envs: &["OMNI_UTILITY_LITELLM_API_KEY", "LITELLM_API_KEY"],
            base_url_env: "OMNI_UTILITY_LITELLM_BASE_URL",
            model_env: "OMNI_UTILITY_LITELLM_MODEL",
            requires_api_key: false,
            category: "gateway",
        },
        ProviderKind::NineRouter => ProviderPreset {
            id: "9router",
            aliases: &["9router", "ninerouter"],
            label: "9Router",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "http://127.0.0.1:20128/v1",
            default_model: "gpt-4.1-mini",
            api_key_envs: &["OMNI_UTILITY_9ROUTER_API_KEY", "NINEROUTER_API_KEY"],
            base_url_env: "OMNI_UTILITY_9ROUTER_BASE_URL",
            model_env: "OMNI_UTILITY_9ROUTER_MODEL",
            requires_api_key: false,
            category: "gateway",
        },
        ProviderKind::CloudflareGateway => ProviderPreset {
            id: "cloudflare",
            aliases: &["cloudflare", "cf-gateway", "cloudflare-ai-gateway"],
            label: "Cloudflare AI Gateway",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "https://gateway.ai.cloudflare.com/v1",
            default_model: "openai/gpt-4.1-mini",
            api_key_envs: &[
                "OMNI_UTILITY_CLOUDFLARE_API_KEY",
                "CF_AIG_TOKEN",
                "CLOUDFLARE_API_TOKEN",
            ],
            base_url_env: "OMNI_UTILITY_CLOUDFLARE_BASE_URL",
            model_env: "OMNI_UTILITY_CLOUDFLARE_MODEL",
            requires_api_key: true,
            category: "gateway",
        },
        ProviderKind::VercelGateway => ProviderPreset {
            id: "vercel",
            aliases: &["vercel", "vercel-ai-gateway"],
            label: "Vercel AI Gateway",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "https://ai-gateway.vercel.sh/v1",
            default_model: "openai/gpt-4.1-mini",
            api_key_envs: &[
                "OMNI_UTILITY_VERCEL_API_KEY",
                "AI_GATEWAY_API_KEY",
                "VERCEL_AI_GATEWAY_API_KEY",
            ],
            base_url_env: "OMNI_UTILITY_VERCEL_BASE_URL",
            model_env: "OMNI_UTILITY_VERCEL_MODEL",
            requires_api_key: true,
            category: "gateway",
        },
        ProviderKind::AzureOpenAi => ProviderPreset {
            id: "azure-openai",
            aliases: &["azure", "azure-openai"],
            label: "Azure OpenAI",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url:
                "https://YOUR-RESOURCE.openai.azure.com/openai/deployments/YOUR-DEPLOYMENT",
            default_model: "gpt-4.1-mini",
            api_key_envs: &["OMNI_UTILITY_AZURE_OPENAI_API_KEY", "AZURE_OPENAI_API_KEY"],
            base_url_env: "OMNI_UTILITY_AZURE_OPENAI_BASE_URL",
            model_env: "OMNI_UTILITY_AZURE_OPENAI_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::Groq => ProviderPreset {
            id: "groq",
            aliases: &["groq"],
            label: "Groq",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "https://api.groq.com/openai/v1",
            default_model: "llama-3.3-70b-versatile",
            api_key_envs: &["OMNI_UTILITY_GROQ_API_KEY", "GROQ_API_KEY"],
            base_url_env: "OMNI_UTILITY_GROQ_BASE_URL",
            model_env: "OMNI_UTILITY_GROQ_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::DeepSeek => ProviderPreset {
            id: "deepseek",
            aliases: &["deepseek"],
            label: "DeepSeek",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "https://api.deepseek.com/v1",
            default_model: "deepseek-chat",
            api_key_envs: &["OMNI_UTILITY_DEEPSEEK_API_KEY", "DEEPSEEK_API_KEY"],
            base_url_env: "OMNI_UTILITY_DEEPSEEK_BASE_URL",
            model_env: "OMNI_UTILITY_DEEPSEEK_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::Mistral => ProviderPreset {
            id: "mistral",
            aliases: &["mistral"],
            label: "Mistral AI",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "https://api.mistral.ai/v1",
            default_model: "mistral-small-latest",
            api_key_envs: &["OMNI_UTILITY_MISTRAL_API_KEY", "MISTRAL_API_KEY"],
            base_url_env: "OMNI_UTILITY_MISTRAL_BASE_URL",
            model_env: "OMNI_UTILITY_MISTRAL_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::XAi => ProviderPreset {
            id: "xai",
            aliases: &["xai", "grok"],
            label: "xAI Grok",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "https://api.x.ai/v1",
            default_model: "grok-3-mini",
            api_key_envs: &["OMNI_UTILITY_XAI_API_KEY", "XAI_API_KEY"],
            base_url_env: "OMNI_UTILITY_XAI_BASE_URL",
            model_env: "OMNI_UTILITY_XAI_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::Together => ProviderPreset {
            id: "together",
            aliases: &["together"],
            label: "Together AI",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "https://api.together.xyz/v1",
            default_model: "meta-llama/Llama-3.3-70B-Instruct-Turbo",
            api_key_envs: &["OMNI_UTILITY_TOGETHER_API_KEY", "TOGETHER_API_KEY"],
            base_url_env: "OMNI_UTILITY_TOGETHER_BASE_URL",
            model_env: "OMNI_UTILITY_TOGETHER_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::Fireworks => ProviderPreset {
            id: "fireworks",
            aliases: &["fireworks"],
            label: "Fireworks AI",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "https://api.fireworks.ai/inference/v1",
            default_model: "accounts/fireworks/models/llama-v3p3-70b-instruct",
            api_key_envs: &["OMNI_UTILITY_FIREWORKS_API_KEY", "FIREWORKS_API_KEY"],
            base_url_env: "OMNI_UTILITY_FIREWORKS_BASE_URL",
            model_env: "OMNI_UTILITY_FIREWORKS_MODEL",
            requires_api_key: true,
            category: "cloud",
        },
        ProviderKind::Vllm => ProviderPreset {
            id: "vllm",
            aliases: &["vllm"],
            label: "vLLM",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "http://127.0.0.1:8000/v1",
            default_model: "default",
            api_key_envs: &["OMNI_UTILITY_VLLM_API_KEY", "VLLM_API_KEY"],
            base_url_env: "OMNI_UTILITY_VLLM_BASE_URL",
            model_env: "OMNI_UTILITY_VLLM_MODEL",
            requires_api_key: false,
            category: "local",
        },
        ProviderKind::LmStudio => ProviderPreset {
            id: "lmstudio",
            aliases: &["lmstudio", "lm-studio"],
            label: "LM Studio",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "http://127.0.0.1:1234/v1",
            default_model: "local-model",
            api_key_envs: &["OMNI_UTILITY_LMSTUDIO_API_KEY", "LMSTUDIO_API_KEY"],
            base_url_env: "OMNI_UTILITY_LMSTUDIO_BASE_URL",
            model_env: "OMNI_UTILITY_LMSTUDIO_MODEL",
            requires_api_key: false,
            category: "local",
        },
        ProviderKind::LlamaCpp => ProviderPreset {
            id: "llamacpp",
            aliases: &["llamacpp", "llama.cpp", "llama-cpp"],
            label: "llama.cpp Server",
            wire_protocol: WireProtocol::OpenAiCompatible,
            default_base_url: "http://127.0.0.1:8080/v1",
            default_model: "local-model",
            api_key_envs: &["OMNI_UTILITY_LLAMACPP_API_KEY", "LLAMACPP_API_KEY"],
            base_url_env: "OMNI_UTILITY_LLAMACPP_BASE_URL",
            model_env: "OMNI_UTILITY_LLAMACPP_MODEL",
            requires_api_key: false,
            category: "local",
        },
    }
}

/// Return all 20 built-in provider presets in canonical order.
#[must_use]
pub fn list_provider_presets() -> Vec<ProviderPreset> {
    ProviderKind::ALL.iter().copied().map(preset_for).collect()
}

fn is_sensitive_header(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "authorization"
            | "proxy-authorization"
            | "cf-aig-authorization"
            | "api-key"
            | "apikey"
            | "x-api-key"
            | "x-goog-api-key"
            | "cookie"
            | "set-cookie"
    ) || lower.contains("token")
        || lower.contains("secret")
        || lower.contains("api-key")
        || lower.contains("apikey")
        || lower.contains("auth")
}

/// Provider configuration.
#[derive(Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Canonical provider id or alias (e.g. `ollama`, `ollama-cloud`, `openai`, `anthropic`, `gemini`).
    pub kind: String,
    /// Base URL.
    pub base_url: String,
    /// Model id.
    pub model: String,
    /// Optional API key (never serialized or printed in `Debug`).
    #[serde(default, skip_serializing)]
    pub api_key: Option<String>,
    /// Extra HTTP headers sent on every request (empty values skipped; sensitive values redacted in `Debug`).
    #[serde(default)]
    pub extra_headers: BTreeMap<String, String>,
    /// Optional provider API version (e.g. Azure OpenAI `api-version`, default `2024-10-21`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_version: Option<String>,
}

impl fmt::Debug for ProviderConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let redacted_key = self.api_key.as_deref().map(|_| "[REDACTED]");
        let redacted_headers: BTreeMap<&str, &str> = self
            .extra_headers
            .iter()
            .map(|(k, v)| {
                let shown = if is_sensitive_header(k) {
                    "[REDACTED]"
                } else {
                    v.as_str()
                };
                (k.as_str(), shown)
            })
            .collect();
        f.debug_struct("ProviderConfig")
            .field("kind", &self.kind)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("api_key", &redacted_key)
            .field("extra_headers", &redacted_headers)
            .field("api_version", &self.api_version)
            .finish()
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn first_non_empty_env(names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| non_empty_env(name))
}

fn interpolate_header_value(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find('}') {
            let var_name = after[..end].trim();
            if var_name.is_empty() {
                return None;
            }
            let val = non_empty_env(var_name)?;
            out.push_str(&val);
            rest = &after[end + 1..];
        } else {
            out.push_str("${");
            rest = after;
        }
    }
    out.push_str(rest);
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

impl ProviderConfig {
    /// Construct a new provider configuration with empty `extra_headers` and no `api_version`.
    #[must_use]
    pub fn new(
        kind: impl Into<String>,
        base_url: impl Into<String>,
        model: impl Into<String>,
        api_key: Option<String>,
    ) -> Self {
        Self {
            kind: kind.into(),
            base_url: base_url.into(),
            model: model.into(),
            api_key,
            extra_headers: BTreeMap::new(),
            api_version: None,
        }
    }

    /// Resolve the typed [`ProviderKind`] for this configuration.
    pub fn provider_kind(&self) -> Result<ProviderKind, String> {
        ProviderKind::parse(&self.kind)
    }

    /// Read provider configuration from environment variables, failing on unknown provider aliases.
    pub fn from_env_checked(kind: Option<&str>) -> Result<Self, String> {
        let raw = kind
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("ollama");
        let parsed = ProviderKind::parse(raw)?;
        let preset = preset_for(parsed);
        let base_url = non_empty_env(preset.base_url_env)
            .unwrap_or_else(|| preset.default_base_url.to_owned());
        let model =
            non_empty_env(preset.model_env).unwrap_or_else(|| preset.default_model.to_owned());
        let api_key = first_non_empty_env(preset.api_key_envs);
        let api_version = if parsed == ProviderKind::AzureOpenAi {
            first_non_empty_env(&[
                "OMNI_UTILITY_AZURE_OPENAI_API_VERSION",
                "AZURE_OPENAI_API_VERSION",
            ])
        } else {
            None
        };
        Ok(Self {
            kind: preset.id.to_owned(),
            base_url,
            model,
            api_key,
            extra_headers: BTreeMap::new(),
            api_version,
        })
    }

    /// Read provider configuration from environment variables.
    ///
    /// Resolves all [`ProviderKind`] aliases via [`ProviderKind::parse`]. When an unrecognized
    /// provider string is passed, its `kind` is preserved so [`Self::provider_kind`] fails loudly
    /// instead of silently falling back to Ollama.
    #[must_use]
    pub fn from_env(kind: Option<&str>) -> Self {
        match Self::from_env_checked(kind) {
            Ok(cfg) => cfg,
            Err(_) => {
                let raw = kind
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("ollama");
                Self::new(raw.to_ascii_lowercase(), String::new(), String::new(), None)
            }
        }
    }

    /// Parse a provider specification such as `openrouter/google/gemini-2.5-flash` or `ollama-cloud/gemma4:31b-cloud`.
    ///
    /// Only the first `/`-delimited segment is stripped when it matches [`ProviderKind::parse`];
    /// nested slashes inside model IDs (e.g. `meta-llama/Llama-3.3-70B-Instruct`) are preserved.
    pub fn from_spec(spec: &str) -> Result<Self, String> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err("empty provider spec".to_owned());
        }
        if let Some((prefix, rest)) = trimmed.split_once('/') {
            if let Ok(kind) = ProviderKind::parse(prefix) {
                let model = rest.trim();
                if model.is_empty() {
                    return Err(format!("missing model name in provider spec: {trimmed}"));
                }
                let mut cfg = Self::from_env_checked(Some(kind.canonical_name()))?;
                cfg.model = model.to_owned();
                return Ok(cfg);
            }
        }
        if let Ok(kind) = ProviderKind::parse(trimmed) {
            return Self::from_env_checked(Some(kind.canonical_name()));
        }
        // Prefix did not match a registered provider; keep full model id on default provider.
        let mut cfg = Self::from_env_checked(None)?;
        cfg.model = trimmed.to_owned();
        Ok(cfg)
    }
}

/// One provider entry in `providers.toml` / `providers.yaml`.
///
/// API keys are resolved exclusively from the environment variable named by `api_key_env`;
/// plaintext secrets are never stored in config structs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderEntry {
    /// Provider kind or alias (also accepted as `protocol`).
    #[serde(default, alias = "protocol")]
    pub kind: Option<String>,
    /// Optional base URL override.
    #[serde(default)]
    pub base_url: Option<String>,
    /// Optional model override.
    #[serde(default)]
    pub model: Option<String>,
    /// Name of the environment variable holding the API key.
    #[serde(default)]
    pub api_key_env: Option<String>,
    /// Extra HTTP headers (supports `${ENV_VAR}` interpolation).
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    /// Optional API version (e.g. Azure OpenAI `api-version`).
    #[serde(default)]
    pub api_version: Option<String>,
}

/// Default timeout (in seconds) for an optional fast-tier LLM attempt before failing over.
pub const DEFAULT_FAST_TIER_TIMEOUT_SECS: u64 = 18;

/// Optional `[system1]` section in `providers.toml` / `providers.yaml`.
///
/// Environment variables (`OMNI_UTILITY_SYSTEM1_*`, `OMNI_UTILITY_S1_DECISION_*`,
/// `OMNI_UTILITY_LAYA_*`) always take precedence over file values.
/// Plaintext `api_key` entries inside `[system1]` are rejected.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct System1FileConfig {
    /// Embedding wire provider (`"ollama"` | `"openai_compatible"`).
    #[serde(default)]
    pub embedding_provider: Option<String>,
    /// Embedding base URL.
    #[serde(default)]
    pub embedding_base_url: Option<String>,
    /// Embedding model name.
    #[serde(default)]
    pub embedding_model: Option<String>,
    /// Lexical confidence threshold below which embeddings/S1 run.
    #[serde(default)]
    pub embedding_threshold: Option<f64>,
    /// Batch size for building the tool embedding cache.
    #[serde(default)]
    pub embedding_batch_size: Option<usize>,
    /// Decision router provider (`"disabled"`, `"auto"`, `"ollama"`, `"laya_serve"`, `"receptron_laya"`, `"jev"`, `"jev_lts"`, `"gemini_decisions"`, `"gemini_decision_1"`, `"laya_candle"`).
    #[serde(default)]
    pub decision_provider: Option<String>,
    /// Decision router endpoint URL.
    #[serde(default)]
    pub decision_endpoint: Option<String>,
    /// Decision router model override.
    #[serde(default)]
    pub decision_model: Option<String>,
    /// Optional server-side conformal abstention threshold in `[0.0, 1.0]`.
    #[serde(default)]
    pub decision_min_confidence: Option<f64>,
    /// Optional server-side token budget override (`64..=131_072`).
    #[serde(default)]
    pub decision_max_len: Option<usize>,
    /// Decision request timeout in milliseconds.
    #[serde(default)]
    pub decision_timeout_ms: Option<u64>,
}

/// Parsed `providers.toml` / `providers.yaml` file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentProvidersFile {
    /// Default provider name or spec (e.g. `"litellm"` or `"openrouter/google/gemini-2.5-flash"`).
    #[serde(default)]
    pub default_provider: Option<String>,
    /// Optional fast-tier provider spec (e.g. `"ollama/qwen3:1.7b"`) tried before the strong primary.
    #[serde(default)]
    pub fast_provider: Option<String>,
    /// Timeout in seconds for fast-tier LLM attempts before failing over (default `18`, clamped `2..=120`).
    #[serde(default)]
    pub fast_timeout_secs: Option<u64>,
    /// Optional `[system1]` embedding and decision router defaults.
    #[serde(default)]
    pub system1: Option<System1FileConfig>,
    /// Ordered fallback provider specs tried when the primary fails.
    #[serde(default)]
    pub fallbacks: Vec<String>,
    /// Named provider entries.
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderEntry>,
}

/// Default config file path resolved from `OMNI_UTILITY_PROVIDERS_FILE` or `~/.omni-utility/providers.toml`.
#[must_use]
pub fn default_providers_file_path() -> PathBuf {
    if let Some(p) = non_empty_env("OMNI_UTILITY_PROVIDERS_FILE") {
        return PathBuf::from(p);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_owned());
    PathBuf::from(home).join(".omni-utility/providers.toml")
}

fn reject_plaintext_secret_toml(value: &toml::Value) -> Result<(), String> {
    if let Some(providers) = value.get("providers").and_then(toml::Value::as_table) {
        for (name, entry) in providers {
            if let Some(table) = entry.as_table() {
                if table.contains_key("api_key") {
                    return Err(format!(
                        "provider `{name}` must not contain a plaintext `api_key`; use `api_key_env` instead"
                    ));
                }
            }
        }
    }
    if let Some(s1) = value.get("system1").and_then(toml::Value::as_table) {
        if s1.contains_key("api_key")
            || s1.contains_key("decision_api_key")
            || s1.contains_key("embedding_api_key")
        {
            return Err(
                "section `[system1]` must not contain a plaintext `api_key`; use `OMNI_UTILITY_LAYA_API_KEY` or `OMNI_UTILITY_SYSTEM1_API_KEY` instead"
                    .to_owned(),
            );
        }
    }
    Ok(())
}

fn reject_plaintext_secret_yaml(value: &serde_yaml::Value) -> Result<(), String> {
    if let Some(providers) = value
        .get("providers")
        .and_then(serde_yaml::Value::as_mapping)
    {
        for (name, entry) in providers {
            if let Some(map) = entry.as_mapping() {
                if map.contains_key(serde_yaml::Value::String("api_key".to_owned())) {
                    let label = name.as_str().unwrap_or("<unknown>");
                    return Err(format!(
                        "provider `{label}` must not contain a plaintext `api_key`; use `api_key_env` instead"
                    ));
                }
            }
        }
    }
    if let Some(s1) = value.get("system1").and_then(serde_yaml::Value::as_mapping) {
        for key in ["api_key", "decision_api_key", "embedding_api_key"] {
            if s1.contains_key(serde_yaml::Value::String(key.to_owned())) {
                return Err(
                    "section `[system1]` must not contain a plaintext `api_key`; use `OMNI_UTILITY_LAYA_API_KEY` or `OMNI_UTILITY_SYSTEM1_API_KEY` instead"
                        .to_owned(),
                );
            }
        }
    }
    Ok(())
}

/// Parse TOML or YAML providers file contents according to file extension (`"toml"`, `"yaml"`, `"yml"`).
pub fn parse_providers_file(raw: &str, ext: &str) -> Result<AgentProvidersFile, String> {
    match ext.trim().to_ascii_lowercase().as_str() {
        "yaml" | "yml" => {
            let val: serde_yaml::Value = serde_yaml::from_str(raw)
                .map_err(|e| format!("failed to parse YAML providers file: {e}"))?;
            reject_plaintext_secret_yaml(&val)?;
            serde_yaml::from_value(val)
                .map_err(|e| format!("invalid YAML providers file schema: {e}"))
        }
        _ => {
            let val: toml::Value = toml::from_str(raw)
                .map_err(|e| format!("failed to parse TOML providers file: {e}"))?;
            reject_plaintext_secret_toml(&val)?;
            val.try_into()
                .map_err(|e| format!("invalid TOML providers file schema: {e}"))
        }
    }
}

/// Load `AgentProvidersFile` from an explicit path, `OMNI_UTILITY_PROVIDERS_FILE`, or `~/.omni-utility/providers.toml`.
///
/// Returns `Ok(None)` only when no explicit path or env var was provided and the default file does not exist.
pub fn load_providers_file(path: Option<&Path>) -> Result<Option<AgentProvidersFile>, String> {
    let (target, required) = if let Some(p) = path {
        (p.to_path_buf(), true)
    } else if let Some(env_path) = non_empty_env("OMNI_UTILITY_PROVIDERS_FILE") {
        (PathBuf::from(env_path), true)
    } else {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_owned());
        let base = PathBuf::from(home).join(".omni-utility");
        let toml_path = base.join("providers.toml");
        if toml_path.exists() {
            (toml_path, true)
        } else {
            let yaml_path = base.join("providers.yaml");
            if yaml_path.exists() {
                (yaml_path, true)
            } else {
                let yml_path = base.join("providers.yml");
                if yml_path.exists() {
                    (yml_path, true)
                } else {
                    (toml_path, false)
                }
            }
        }
    };

    if !target.exists() {
        if required {
            return Err(format!("providers file not found: {}", target.display()));
        }
        return Ok(None);
    }

    let raw = std::fs::read_to_string(&target)
        .map_err(|e| format!("failed to read providers file {}: {e}", target.display()))?;
    let ext = target
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("toml");
    let parsed = parse_providers_file(&raw, ext)?;
    Ok(Some(parsed))
}

fn config_from_entry(name: &str, entry: &ProviderEntry) -> Result<ProviderConfig, String> {
    let kind_raw = entry
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(name);
    let kind = ProviderKind::parse(kind_raw)?;
    let mut cfg = ProviderConfig::from_env_checked(Some(kind.canonical_name()))?;
    if let Some(base_url) = entry
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        cfg.base_url = base_url.to_owned();
    }
    if let Some(model) = entry
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        cfg.model = model.to_owned();
    }
    if let Some(env_name) = entry
        .api_key_env
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        // Strictly honor the configured env var instead of inheriting a preset's fallback key.
        cfg.api_key = non_empty_env(env_name);
    }
    for (k, v) in &entry.headers {
        let key = k.trim();
        if key.is_empty() {
            continue;
        }
        if let Some(val) = interpolate_header_value(v) {
            cfg.extra_headers.insert(key.to_owned(), val);
        }
    }
    if let Some(ver) = entry
        .api_version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        cfg.api_version = Some(ver.to_owned());
    }
    Ok(cfg)
}

fn resolve_single_spec(
    spec: &str,
    file: Option<&AgentProvidersFile>,
) -> Result<ProviderConfig, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("empty provider spec".to_owned());
    }
    if let Some(f) = file {
        if let Some(entry) = f.providers.get(trimmed) {
            return config_from_entry(trimmed, entry);
        }
    }
    if let Some((prefix, rest)) = trimmed.split_once('/') {
        let model_part = rest.trim();
        if let Some(f) = file {
            if let Some(entry) = f.providers.get(prefix) {
                if model_part.is_empty() {
                    return Err(format!("missing model name in provider spec: {trimmed}"));
                }
                let mut cfg = config_from_entry(prefix, entry)?;
                cfg.model = model_part.to_owned();
                return Ok(cfg);
            }
        }
        if let Ok(kind) = ProviderKind::parse(prefix) {
            if model_part.is_empty() {
                return Err(format!("missing model name in provider spec: {trimmed}"));
            }
            let mut cfg =
                if let Some(entry) = file.and_then(|f| f.providers.get(kind.canonical_name())) {
                    config_from_entry(kind.canonical_name(), entry)?
                } else {
                    ProviderConfig::from_env_checked(Some(kind.canonical_name()))?
                };
            cfg.model = model_part.to_owned();
            return Ok(cfg);
        }
    }
    if let Ok(kind) = ProviderKind::parse(trimmed) {
        if let Some(entry) = file.and_then(|f| f.providers.get(kind.canonical_name())) {
            return config_from_entry(kind.canonical_name(), entry);
        }
        return ProviderConfig::from_env_checked(Some(kind.canonical_name()));
    }
    ProviderConfig::from_spec(trimmed)
}

/// Resolve an ordered, deduplicated fallback chain merging CLI overrides,
/// `OMNI_UTILITY_LLM_FALLBACKS`, and `providers.toml` / `providers.yaml`.
pub fn resolve_provider_chain(
    primary_spec: Option<&str>,
    model_override: Option<&str>,
    base_url_override: Option<&str>,
    extra_fallbacks: &[String],
) -> Result<Vec<ProviderConfig>, String> {
    let file = load_providers_file(None)?;

    let primary_raw = primary_spec
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| non_empty_env("OMNI_UTILITY_LLM_PROVIDER"))
        .or_else(|| {
            file.as_ref()
                .and_then(|f| f.default_provider.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "ollama".to_owned());

    let mut primary = resolve_single_spec(&primary_raw, file.as_ref())?;
    if let Some(m) = model_override.map(str::trim).filter(|s| !s.is_empty()) {
        primary.model = m.to_owned();
    }
    if let Some(u) = base_url_override.map(str::trim).filter(|s| !s.is_empty()) {
        primary.base_url = u.to_owned();
    }

    let mut seen = HashSet::new();
    let key_of = |c: &ProviderConfig| {
        let canon = c
            .provider_kind()
            .map_or_else(|_| c.kind.clone(), |k| k.canonical_name().to_owned());
        (
            canon,
            c.base_url.trim_end_matches('/').to_owned(),
            c.model.clone(),
        )
    };

    seen.insert(key_of(&primary));
    let mut chain = vec![primary];

    let mut fallback_specs: Vec<String> = Vec::new();
    fallback_specs.extend(extra_fallbacks.iter().cloned());
    if let Some(env_fb) = non_empty_env("OMNI_UTILITY_LLM_FALLBACKS") {
        for item in env_fb.split(',') {
            let trimmed = item.trim();
            if !trimmed.is_empty() {
                fallback_specs.push(trimmed.to_owned());
            }
        }
    }
    if let Some(f) = &file {
        fallback_specs.extend(f.fallbacks.iter().cloned());
    }

    for spec in fallback_specs {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cfg = resolve_single_spec(trimmed, file.as_ref())?;
        if seen.insert(key_of(&cfg)) {
            chain.push(cfg);
        }
    }

    Ok(chain)
}

/// Resolve the fast-tier LLM timeout in seconds (`OMNI_UTILITY_FAST_TIMEOUT_SECS` ->
/// `providers.toml` `fast_timeout_secs` -> [`DEFAULT_FAST_TIER_TIMEOUT_SECS`]), clamped to `2..=120`.
#[must_use]
pub fn resolve_fast_timeout_secs() -> u64 {
    if let Some(secs) = non_empty_env("OMNI_UTILITY_FAST_TIMEOUT_SECS")
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&v| v > 0)
    {
        return secs.clamp(2, 120);
    }
    if let Ok(Some(file)) = load_providers_file(None) {
        if let Some(secs) = file.fast_timeout_secs.filter(|&v| v > 0) {
            return secs.clamp(2, 120);
        }
    }
    DEFAULT_FAST_TIER_TIMEOUT_SECS
}

fn canonical_provider_key(c: &ProviderConfig) -> (String, String, String) {
    let canon = c
        .provider_kind()
        .map_or_else(|_| c.kind.clone(), |k| k.canonical_name().to_owned());
    (
        canon,
        c.base_url.trim_end_matches('/').to_owned(),
        c.model.clone(),
    )
}

fn looks_like_local_ollama_model(model: &str) -> bool {
    let lower = model.trim().to_ascii_lowercase();
    if lower.is_empty() || lower.contains(":cloud") || lower.contains("-cloud") {
        return false;
    }
    if let Some((prefix, _)) = lower.split_once('/') {
        matches!(prefix, "ollama" | "ollama-local" | "ollama_local")
    } else {
        true
    }
}

/// Resolve an optional fast-tier LLM provider with credential isolation.
///
/// Precedence:
/// 1. CLI `--fast-provider` / `--fast-model`
/// 2. Env `OMNI_UTILITY_FAST_PROVIDER` / `OMNI_UTILITY_FAST_MODEL`
/// 3. `providers.toml` `fast_provider`
///
/// When only a local Ollama fast model is specified (no explicit provider), routes strictly to
/// `http://127.0.0.1:11434` with `api_key: None` so cloud credentials are never forwarded locally.
pub fn resolve_fast_provider(
    cli_fast_provider: Option<&str>,
    cli_fast_model: Option<&str>,
    primary: Option<&ProviderConfig>,
) -> Result<Option<ProviderConfig>, String> {
    let file = load_providers_file(None)?;
    let explicit_spec = cli_fast_provider
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| non_empty_env("OMNI_UTILITY_FAST_PROVIDER"))
        .or_else(|| {
            file.as_ref()
                .and_then(|f| f.fast_provider.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        });
    let model_override = cli_fast_model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| non_empty_env("OMNI_UTILITY_FAST_MODEL"));
    let base_url_override = non_empty_env("OMNI_UTILITY_FAST_BASE_URL");

    let mut cfg = if let Some(spec) = explicit_spec {
        let mut c = resolve_single_spec(&spec, file.as_ref())?;
        if let Some(m) = model_override {
            c.model = m;
        }
        c
    } else if let Some(raw_model) = model_override {
        if looks_like_local_ollama_model(&raw_model) {
            let trimmed_model = raw_model
                .strip_prefix("ollama/")
                .or_else(|| raw_model.strip_prefix("ollama-local/"))
                .or_else(|| raw_model.strip_prefix("ollama_local/"))
                .unwrap_or(&raw_model)
                .to_owned();
            // Credential isolation: never forward a cloud primary API key to local Ollama.
            ProviderConfig::new(
                ProviderKind::OllamaLocal.canonical_name(),
                "http://127.0.0.1:11434",
                trimmed_model,
                None,
            )
        } else if let Some(p) = primary {
            let mut c = p.clone();
            c.model = raw_model;
            c
        } else {
            let mut c = resolve_single_spec("ollama", file.as_ref())?;
            c.model = raw_model;
            c
        }
    } else {
        return Ok(None);
    };

    if let Some(u) = base_url_override {
        cfg.base_url = u;
    }

    if let Some(p) = primary {
        if canonical_provider_key(&cfg) == canonical_provider_key(p) {
            return Ok(None);
        }
    }

    Ok(Some(cfg))
}

/// One assistant turn.
#[derive(Debug, Clone)]
pub struct AssistantTurn {
    /// Text content.
    pub content: String,
    /// Tool calls: `[(id, name, arguments)]`.
    pub tool_calls: Vec<(String, String, Value)>,
}

/// Outcome of [`chat_with_fallback`] including winning provider metadata and prior failures.
#[derive(Debug, Clone)]
pub struct ChatAttemptResult {
    /// Assistant turn returned by the winning provider.
    pub turn: AssistantTurn,
    /// Provider kind id that succeeded.
    pub provider_kind: String,
    /// Model id that succeeded.
    pub model: String,
    /// Number of providers attempted (1-indexed).
    pub attempts: usize,
    /// Redacted errors from earlier providers in the chain.
    pub fallback_errors: Vec<String>,
}

fn redact_config_secrets(text: &str, config: &ProviderConfig) -> String {
    let mut out = text.to_owned();
    if let Some(key) = config.api_key.as_deref() {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            out = out.replace(trimmed, "[REDACTED]");
        }
    }
    for (k, v) in &config.extra_headers {
        if is_sensitive_header(k) {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                out = out.replace(trimmed, "[REDACTED]");
            }
        }
    }
    out
}

fn build_extra_headers(config: &ProviderConfig) -> Result<HeaderMap, String> {
    let mut headers = HeaderMap::new();
    for (raw_name, raw_val) in &config.extra_headers {
        let name = raw_name.trim();
        let val = raw_val.trim();
        if name.is_empty() || val.is_empty() {
            continue;
        }
        let header_name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| format!("invalid header name: {name}"))?;
        let header_val =
            HeaderValue::from_str(val).map_err(|_| format!("invalid header value for: {name}"))?;
        headers.insert(header_name, header_val);
    }
    Ok(headers)
}

fn extract_tool_call_parts(raw: &Value) -> (String, String, Value) {
    let id = raw
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("call_0")
        .to_owned();
    let func = raw.get("function").unwrap_or(raw);
    let name = func
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let args_obj = match func.get("arguments").or_else(|| raw.get("input")) {
        Some(Value::Object(map)) => Value::Object(map.clone()),
        Some(Value::String(s)) => match serde_json::from_str::<Value>(s) {
            Ok(Value::Object(map)) => Value::Object(map),
            _ => Value::Object(Map::new()),
        },
        _ => Value::Object(Map::new()),
    };
    (id, name, args_obj)
}

fn strip_json_schema_defaults(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                if k == "default" {
                    continue;
                }
                out.insert(k.clone(), strip_json_schema_defaults(v));
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(strip_json_schema_defaults).collect()),
        other => other.clone(),
    }
}

/// Build an OpenAI `/chat/completions` or Ollama `/api/chat` wire JSON payload.
///
/// For `ProviderKind::OllamaLocal | ProviderKind::OllamaCloud`, `function.arguments` is serialized
/// as a JSON object; for OpenAI-compatible providers, it is serialized as a JSON string.
#[must_use]
pub fn build_openai_payload(config: &ProviderConfig, messages: &[ChatMessage]) -> Value {
    let is_ollama = ProviderKind::parse(&config.kind).map_or_else(
        |_| config.kind.starts_with("ollama"),
        ProviderKind::is_ollama,
    );

    let mapped_messages: Vec<Value> = messages
        .iter()
        .map(|m| {
            let mut o = Map::new();
            o.insert("role".into(), json!(m.role));
            o.insert("content".into(), json!(m.content));
            if let Some(tc) = &m.tool_calls {
                if let Some(arr) = tc.as_array() {
                    let normalized: Vec<Value> = arr
                        .iter()
                        .map(|call| {
                            let (id, name, args_obj) = extract_tool_call_parts(call);
                            let wire_args = if is_ollama {
                                args_obj
                            } else {
                                Value::String(
                                    serde_json::to_string(&args_obj)
                                        .unwrap_or_else(|_| "{}".to_owned()),
                                )
                            };
                            json!({
                                "id": id,
                                "type": "function",
                                "function": {
                                    "name": name,
                                    "arguments": wire_args,
                                }
                            })
                        })
                        .collect();
                    o.insert("tool_calls".into(), Value::Array(normalized));
                } else {
                    o.insert("tool_calls".into(), tc.clone());
                }
            }
            if let Some(id) = &m.tool_call_id {
                o.insert("tool_call_id".into(), json!(id));
            }
            Value::Object(o)
        })
        .collect();

    let mut body = json!({
        "model": config.model,
        "messages": mapped_messages,
        "tools": tool_definitions(),
        "stream": false
    });
    if is_ollama {
        if let Some(obj) = body.as_object_mut() {
            obj.insert("stream".into(), json!(false));
            obj.insert(
                "options".into(),
                json!({"num_predict": 512, "temperature": 0}),
            );
        }
    }
    body
}

/// Build an Anthropic `/v1/messages` wire JSON payload with `tool_use` and `tool_result` blocks.
#[must_use]
pub fn build_anthropic_payload(config: &ProviderConfig, messages: &[ChatMessage]) -> Value {
    let system_text = messages
        .iter()
        .filter(|m| m.role == "system" && !m.content.trim().is_empty())
        .map(|m| m.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");

    let mut wire_messages: Vec<Value> = Vec::new();
    for m in messages.iter().filter(|m| m.role != "system") {
        match m.role.as_str() {
            "assistant" => {
                if let Some(arr) = m
                    .tool_calls
                    .as_ref()
                    .and_then(Value::as_array)
                    .filter(|a| !a.is_empty())
                {
                    let mut blocks = Vec::with_capacity(arr.len() + 1);
                    if !m.content.is_empty() {
                        blocks.push(json!({"type": "text", "text": m.content}));
                    }
                    for tc in arr {
                        let (id, name, input_obj) = extract_tool_call_parts(tc);
                        blocks.push(json!({
                            "type": "tool_use",
                            "id": id,
                            "name": name,
                            "input": input_obj,
                        }));
                    }
                    wire_messages.push(json!({"role": "assistant", "content": blocks}));
                } else {
                    wire_messages.push(json!({"role": "assistant", "content": m.content}));
                }
            }
            "tool" => {
                let block = json!({
                    "type": "tool_result",
                    "tool_use_id": m.tool_call_id.as_deref().unwrap_or("call_0"),
                    "content": m.content,
                });
                let merged_into_prev = if let Some(last) = wire_messages.last_mut() {
                    if last.get("role").and_then(Value::as_str) == Some("user") {
                        if let Some(arr) = last.get_mut("content").and_then(Value::as_array_mut) {
                            if arr
                                .first()
                                .and_then(|b| b.get("type"))
                                .and_then(Value::as_str)
                                == Some("tool_result")
                            {
                                arr.push(block.clone());
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                };
                if !merged_into_prev {
                    wire_messages.push(json!({"role": "user", "content": [block]}));
                }
            }
            _ => {
                wire_messages.push(json!({"role": "user", "content": m.content}));
            }
        }
    }

    let tools = tool_definitions()
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|t| {
            let f = &t["function"];
            json!({
                "name": f["name"],
                "description": f["description"],
                "input_schema": f["parameters"],
            })
        })
        .collect::<Vec<_>>();

    let mut body = Map::new();
    body.insert("model".into(), json!(config.model));
    body.insert("max_tokens".into(), json!(2048));
    if !system_text.is_empty() {
        body.insert("system".into(), json!(system_text));
    }
    body.insert("messages".into(), Value::Array(wire_messages));
    body.insert("tools".into(), Value::Array(tools));
    Value::Object(body)
}

/// Build a Google Gemini native `generateContent` JSON payload with `functionDeclarations`,
/// `functionCall`, and `functionResponse` parts.
#[must_use]
pub fn build_gemini_payload(_config: &ProviderConfig, messages: &[ChatMessage]) -> Value {
    let system_text = messages
        .iter()
        .filter(|m| m.role == "system" && !m.content.trim().is_empty())
        .map(|m| m.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");

    let mut call_names: HashMap<String, String> = HashMap::new();
    let mut contents: Vec<Value> = Vec::new();

    for m in messages.iter().filter(|m| m.role != "system") {
        match m.role.as_str() {
            "assistant" => {
                let mut parts: Vec<Value> = Vec::new();
                if !m.content.is_empty() {
                    parts.push(json!({"text": m.content}));
                }
                if let Some(arr) = m.tool_calls.as_ref().and_then(Value::as_array) {
                    for tc in arr {
                        let (id, name, args_obj) = extract_tool_call_parts(tc);
                        if !id.is_empty() && !name.is_empty() {
                            call_names.insert(id, name.clone());
                        }
                        parts.push(json!({
                            "functionCall": {
                                "name": name,
                                "args": args_obj,
                            }
                        }));
                    }
                }
                if parts.is_empty() {
                    parts.push(json!({"text": ""}));
                }
                contents.push(json!({"role": "model", "parts": parts}));
            }
            "tool" => {
                let call_id = m.tool_call_id.as_deref().unwrap_or("call_0");
                let func_name = call_names
                    .get(call_id)
                    .map_or(call_id, String::as_str)
                    .to_owned();
                let response_obj = match serde_json::from_str::<Value>(&m.content) {
                    Ok(Value::Object(map)) => Value::Object(map),
                    Ok(other) => json!({"result": other}),
                    Err(_) => json!({"result": m.content}),
                };
                let part = json!({
                    "functionResponse": {
                        "name": func_name,
                        "response": response_obj,
                    }
                });
                let merged_into_prev = if let Some(last) = contents.last_mut() {
                    if last.get("role").and_then(Value::as_str) == Some("user") {
                        if let Some(arr) = last.get_mut("parts").and_then(Value::as_array_mut) {
                            if arr
                                .first()
                                .and_then(|p| p.get("functionResponse"))
                                .is_some()
                            {
                                arr.push(part.clone());
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                };
                if !merged_into_prev {
                    contents.push(json!({"role": "user", "parts": [part]}));
                }
            }
            _ => {
                contents.push(json!({
                    "role": "user",
                    "parts": [{"text": m.content}],
                }));
            }
        }
    }

    let function_declarations: Vec<Value> = tool_definitions()
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|t| {
            let f = &t["function"];
            json!({
                "name": f["name"],
                "description": f["description"],
                "parameters": strip_json_schema_defaults(&f["parameters"]),
            })
        })
        .collect();

    let mut body = Map::new();
    if !system_text.is_empty() {
        body.insert(
            "systemInstruction".into(),
            json!({"parts": [{"text": system_text}]}),
        );
    }
    body.insert("contents".into(), Value::Array(contents));
    body.insert(
        "tools".into(),
        json!([{"functionDeclarations": function_declarations}]),
    );
    Value::Object(body)
}

fn resolve_azure_chat_url(base_url: &str, api_version: Option<&str>) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    let (path_part, query_part) = match trimmed.split_once('?') {
        Some((p, q)) => (p.trim_end_matches('/'), Some(q)),
        None => (trimmed, None),
    };
    let full_path = if path_part.ends_with("/chat/completions") {
        path_part.to_owned()
    } else {
        format!("{path_part}/chat/completions")
    };
    let ver = api_version
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_AZURE_API_VERSION);
    match query_part {
        Some(q) if q.split('&').any(|kv| kv.starts_with("api-version=")) => {
            format!("{full_path}?{q}")
        }
        Some(q) if !q.is_empty() => format!("{full_path}?{q}&api-version={ver}"),
        _ => format!("{full_path}?api-version={ver}"),
    }
}

/// Send a single chat request to the configured provider.
pub async fn chat(
    config: &ProviderConfig,
    messages: &[ChatMessage],
) -> Result<AssistantTurn, String> {
    let kind = config.provider_kind()?;
    match kind.wire_protocol() {
        WireProtocol::Ollama | WireProtocol::OpenAiCompatible => {
            chat_openai_like(config, kind, messages).await
        }
        WireProtocol::Anthropic => chat_anthropic(config, messages).await,
        WireProtocol::Gemini => chat_gemini(config, messages).await,
    }
}

/// Try each provider in `chain` sequentially until one succeeds, returning winning metadata
/// and redacted error strings from any earlier failed attempts.
pub async fn chat_with_fallback(
    chain: &[ProviderConfig],
    messages: &[ChatMessage],
) -> Result<ChatAttemptResult, String> {
    if chain.is_empty() {
        return Err("provider list is empty".to_owned());
    }
    let mut fallback_errors = Vec::new();
    for (idx, cfg) in chain.iter().enumerate() {
        match chat(cfg, messages).await {
            Ok(turn) => {
                return Ok(ChatAttemptResult {
                    turn,
                    provider_kind: cfg.kind.clone(),
                    model: cfg.model.clone(),
                    attempts: idx + 1,
                    fallback_errors,
                });
            }
            Err(err) => {
                let redacted = redact_config_secrets(&err, cfg);
                fallback_errors.push(format!("{} ({}): {}", cfg.kind, cfg.model, redacted));
            }
        }
    }
    Err(format!(
        "all {} providers failed: {}",
        fallback_errors.len(),
        fallback_errors.join(" | ")
    ))
}

async fn chat_openai_like(
    config: &ProviderConfig,
    kind: ProviderKind,
    messages: &[ChatMessage],
) -> Result<AssistantTurn, String> {
    let is_ollama = kind.is_ollama();
    let url = if is_ollama {
        format!("{}/api/chat", config.base_url.trim_end_matches('/'))
    } else if kind == ProviderKind::AzureOpenAi {
        resolve_azure_chat_url(&config.base_url, config.api_version.as_deref())
    } else {
        format!("{}/chat/completions", config.base_url.trim_end_matches('/'))
    };
    let body = build_openai_payload(config, messages);
    let extra = build_extra_headers(config)?;
    let mut req = llm_client_for(&url).post(&url).headers(extra).json(&body);
    if let Some(k) = config
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if kind == ProviderKind::AzureOpenAi {
            req = req.header("api-key", k);
        } else {
            req = req.bearer_auth(k);
        }
    }
    let resp = req
        .send()
        .await
        .map_err(|e| redact_config_secrets(&e.to_string(), config))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(redact_config_secrets(
            &format!("provider HTTP {status}: {text}"),
            config,
        ));
    }
    let v: Value = resp
        .json()
        .await
        .map_err(|e| redact_config_secrets(&e.to_string(), config))?;
    let msg = if is_ollama {
        v.get("message").cloned().unwrap_or(Value::Null)
    } else {
        v.pointer("/choices/0/message")
            .cloned()
            .unwrap_or(Value::Null)
    };
    let content = msg
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let mut calls = Vec::new();
    if let Some(arr) = msg.get("tool_calls").and_then(Value::as_array) {
        for c in arr {
            let f = c.get("function").unwrap_or(c);
            let name = f
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let id = c
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("call_0")
                .to_owned();
            let args = match f.get("arguments") {
                Some(Value::String(s)) => serde_json::from_str(s).unwrap_or(Value::Null),
                Some(v) => v.clone(),
                None => Value::Null,
            };
            calls.push((id, name, args));
        }
    }
    Ok(AssistantTurn {
        content,
        tool_calls: calls,
    })
}

async fn chat_anthropic(
    config: &ProviderConfig,
    messages: &[ChatMessage],
) -> Result<AssistantTurn, String> {
    let key = config
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "missing OMNI_UTILITY_ANTHROPIC_API_KEY".to_owned())?;
    let url = format!("{}/messages", config.base_url.trim_end_matches('/'));
    let body = build_anthropic_payload(config, messages);
    let extra = build_extra_headers(config)?;
    let resp = llm_client_for(&url)
        .post(&url)
        .headers(extra)
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await
        .map_err(|e| redact_config_secrets(&e.to_string(), config))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(redact_config_secrets(
            &format!("anthropic HTTP {status}: {text}"),
            config,
        ));
    }
    let v: Value = resp
        .json()
        .await
        .map_err(|e| redact_config_secrets(&e.to_string(), config))?;
    let mut content = String::new();
    let mut calls = Vec::new();
    if let Some(blocks) = v.get("content").and_then(Value::as_array) {
        for b in blocks {
            match b.get("type").and_then(Value::as_str) {
                Some("text") => {
                    content.push_str(b.get("text").and_then(Value::as_str).unwrap_or(""));
                }
                Some("tool_use") => {
                    calls.push((
                        b.get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("call_0")
                            .to_owned(),
                        b.get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        b.get("input").cloned().unwrap_or(Value::Null),
                    ));
                }
                _ => {}
            }
        }
    }
    Ok(AssistantTurn {
        content,
        tool_calls: calls,
    })
}

async fn chat_gemini(
    config: &ProviderConfig,
    messages: &[ChatMessage],
) -> Result<AssistantTurn, String> {
    let base = config.base_url.trim().trim_end_matches('/');
    let model = config
        .model
        .strip_prefix("models/")
        .unwrap_or(&config.model);
    let url = format!("{base}/models/{model}:generateContent");
    let body = build_gemini_payload(config, messages);
    let extra = build_extra_headers(config)?;
    let mut req = llm_client_for(&url).post(&url).headers(extra).json(&body);
    if let Some(key) = config
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        req = req.header("x-goog-api-key", key);
    } else if !is_loopback_url(&url) {
        return Err("missing OMNI_UTILITY_GEMINI_API_KEY".to_owned());
    }
    let resp = req
        .send()
        .await
        .map_err(|e| redact_config_secrets(&e.to_string(), config))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(redact_config_secrets(
            &format!("gemini HTTP {status}: {text}"),
            config,
        ));
    }
    let v: Value = resp
        .json()
        .await
        .map_err(|e| redact_config_secrets(&e.to_string(), config))?;
    let mut content = String::new();
    let mut calls = Vec::new();
    if let Some(parts) = v
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
    {
        for (idx, part) in parts.iter().enumerate() {
            if let Some(text) = part.get("text").and_then(Value::as_str) {
                content.push_str(text);
            }
            if let Some(fc) = part.get("functionCall") {
                let name = fc
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let id = fc
                    .get("id")
                    .and_then(Value::as_str)
                    .map_or_else(|| format!("gemini_call_{idx}"), str::to_owned);
                let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                calls.push((id, name, args));
            }
        }
    }
    Ok(AssistantTurn {
        content,
        tool_calls: calls,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[derive(Debug, Clone)]
    struct RecordedRequest {
        path: String,
        headers: BTreeMap<String, String>,
        body: Value,
    }

    struct MockServer {
        base_url: String,
        requests: Arc<Mutex<Vec<RecordedRequest>>>,
        count: Arc<AtomicUsize>,
        stop: Arc<AtomicBool>,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl Drop for MockServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            let _ = std::net::TcpStream::connect(self.base_url.trim_start_matches("http://"));
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    fn spawn_mock_server<F>(handler: F) -> MockServer
    where
        F: Fn(usize, &RecordedRequest) -> (u16, Value) + Send + Sync + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        listener.set_nonblocking(true).expect("nonblocking");
        let addr = listener.local_addr().expect("local addr");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let reqs_clone = Arc::clone(&requests);
        let count = Arc::new(AtomicUsize::new(0));
        let count_clone = Arc::clone(&count);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop);

        let handle = std::thread::spawn(move || {
            while !stop_clone.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        if stop_clone.load(Ordering::SeqCst) {
                            break;
                        }
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let Some(req) = read_http_request(&mut stream) else {
                            continue;
                        };
                        let idx = count_clone.fetch_add(1, Ordering::SeqCst);
                        let (status, resp_body) = handler(idx, &req);
                        reqs_clone.lock().unwrap().push(req);
                        let payload = serde_json::to_vec(&resp_body).unwrap_or_default();
                        let reason = match status {
                            200 => "OK",
                            503 => "Service Unavailable",
                            401 => "Unauthorized",
                            _ => "Status",
                        };
                        let response = format!(
                            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            payload.len()
                        );
                        let _ = stream.write_all(response.as_bytes());
                        let _ = stream.write_all(&payload);
                        let _ = stream.flush();
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        MockServer {
            base_url: format!("http://{addr}"),
            requests,
            count,
            stop,
            handle: Some(handle),
        }
    }

    fn read_http_request(stream: &mut std::net::TcpStream) -> Option<RecordedRequest> {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let header_end = loop {
            match stream.read(&mut chunk) {
                Ok(0) => return None,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        break pos + 4;
                    }
                }
                Err(_) => return None,
            }
        };
        let header_str = String::from_utf8_lossy(&buf[..header_end]).into_owned();
        let mut lines = header_str.lines();
        let request_line = lines.next()?;
        let path = request_line.split_whitespace().nth(1)?.to_owned();
        let mut headers = BTreeMap::new();
        let mut content_length = 0usize;
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let kl = k.trim().to_ascii_lowercase();
                let vt = v.trim().to_owned();
                if kl == "content-length" {
                    content_length = vt.parse::<usize>().unwrap_or(0);
                }
                headers.insert(kl, vt);
            }
        }
        while buf.len() < header_end + content_length {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                Err(_) => break,
            }
        }
        let body_bytes = &buf[header_end..buf.len().min(header_end + content_length)];
        let body = serde_json::from_slice(body_bytes).unwrap_or(Value::Null);
        Some(RecordedRequest {
            path,
            headers,
            body,
        })
    }

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!(
            "omni-utility-providers-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn all_twenty_presets_and_aliases_parse() {
        let presets = list_provider_presets();
        assert_eq!(presets.len(), 20);

        let ollama = presets.iter().find(|p| p.id == "ollama").unwrap();
        assert_eq!(ollama.default_model, "gemma4:31b-cloud");
        assert_eq!(ollama.wire_protocol, WireProtocol::Ollama);
        assert_eq!(ollama.category, "local");

        let ollama_cloud = presets.iter().find(|p| p.id == "ollama-cloud").unwrap();
        assert_eq!(ollama_cloud.default_model, "gemma4:31b-cloud");
        assert_eq!(ollama_cloud.wire_protocol, WireProtocol::Ollama);
        assert_eq!(
            ollama_cloud.api_key_envs,
            &["OMNI_UTILITY_OLLAMA_CLOUD_API_KEY", "OLLAMA_API_KEY"]
        );

        let aliases = [
            ("ollama", ProviderKind::OllamaLocal),
            ("ollama-local", ProviderKind::OllamaLocal),
            ("ollama_local", ProviderKind::OllamaLocal),
            ("ollama-cloud", ProviderKind::OllamaCloud),
            ("ollama_cloud", ProviderKind::OllamaCloud),
            ("ollama-cloud-api", ProviderKind::OllamaCloud),
            ("openai", ProviderKind::OpenAi),
            ("openai-compatible", ProviderKind::OpenAi),
            ("openai_compatible", ProviderKind::OpenAi),
            ("custom", ProviderKind::OpenAi),
            ("anthropic", ProviderKind::Anthropic),
            ("claude", ProviderKind::Anthropic),
            ("gemini", ProviderKind::Gemini),
            ("google", ProviderKind::Gemini),
            ("google-gemini", ProviderKind::Gemini),
            ("openrouter", ProviderKind::OpenRouter),
            ("litellm", ProviderKind::LiteLlm),
            ("9router", ProviderKind::NineRouter),
            ("ninerouter", ProviderKind::NineRouter),
            ("cloudflare", ProviderKind::CloudflareGateway),
            ("cf-gateway", ProviderKind::CloudflareGateway),
            ("cloudflare-ai-gateway", ProviderKind::CloudflareGateway),
            ("vercel", ProviderKind::VercelGateway),
            ("vercel-ai-gateway", ProviderKind::VercelGateway),
            ("azure", ProviderKind::AzureOpenAi),
            ("azure-openai", ProviderKind::AzureOpenAi),
            ("groq", ProviderKind::Groq),
            ("deepseek", ProviderKind::DeepSeek),
            ("mistral", ProviderKind::Mistral),
            ("xai", ProviderKind::XAi),
            ("grok", ProviderKind::XAi),
            ("together", ProviderKind::Together),
            ("fireworks", ProviderKind::Fireworks),
            ("vllm", ProviderKind::Vllm),
            ("lmstudio", ProviderKind::LmStudio),
            ("lm-studio", ProviderKind::LmStudio),
            ("llamacpp", ProviderKind::LlamaCpp),
            ("llama.cpp", ProviderKind::LlamaCpp),
            ("llama-cpp", ProviderKind::LlamaCpp),
        ];

        for (alias, expected) in aliases {
            let parsed = ProviderKind::parse(alias).expect(alias);
            assert_eq!(parsed, expected, "alias `{alias}` mismatch");
            assert_eq!(
                ProviderKind::parse(parsed.canonical_name()).unwrap(),
                expected
            );
        }

        assert!(ProviderKind::OllamaLocal.is_ollama());
        assert!(ProviderKind::OllamaCloud.is_ollama());
        assert!(!ProviderKind::OpenAi.is_ollama());
        assert_eq!(ProviderKind::Gemini.wire_protocol(), WireProtocol::Gemini);
        assert_eq!(
            ProviderKind::Anthropic.wire_protocol(),
            WireProtocol::Anthropic
        );
        assert_eq!(
            ProviderKind::OpenRouter.wire_protocol(),
            WireProtocol::OpenAiCompatible
        );
        assert!(ProviderKind::parse("no-such-provider").is_err());
    }

    #[test]
    fn from_env_resolves_openai_compatible_and_ollama_cloud_fallback() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        std::env::remove_var("OMNI_UTILITY_OLLAMA_CLOUD_API_KEY");
        std::env::set_var("OLLAMA_API_KEY", "ollama-fallback-key");
        std::env::set_var("OMNI_UTILITY_OPENAI_BASE_URL", "http://127.0.0.1:9999/v1");
        std::env::set_var("OMNI_UTILITY_OPENAI_MODEL", "custom-model");

        let compat = ProviderConfig::from_env(Some("openai-compatible"));
        assert_eq!(compat.provider_kind().unwrap(), ProviderKind::OpenAi);
        assert_eq!(compat.base_url, "http://127.0.0.1:9999/v1");
        assert_eq!(compat.model, "custom-model");
        assert_ne!(compat.kind, "ollama");

        let custom = ProviderConfig::from_env_checked(Some("custom")).unwrap();
        assert_eq!(custom.provider_kind().unwrap(), ProviderKind::OpenAi);

        let cloud = ProviderConfig::from_env_checked(Some("ollama-cloud")).unwrap();
        assert_eq!(cloud.model, "gemma4:31b-cloud");
        assert_eq!(cloud.api_key.as_deref(), Some("ollama-fallback-key"));

        std::env::set_var("OMNI_UTILITY_OLLAMA_CLOUD_API_KEY", "ollama-primary-key");
        let cloud2 = ProviderConfig::from_env_checked(Some("ollama-cloud")).unwrap();
        assert_eq!(cloud2.api_key.as_deref(), Some("ollama-primary-key"));

        let bogus = ProviderConfig::from_env(Some("definitely-unknown"));
        assert!(bogus.provider_kind().is_err());
        assert!(ProviderConfig::from_env_checked(Some("definitely-unknown")).is_err());

        std::env::remove_var("OMNI_UTILITY_OLLAMA_CLOUD_API_KEY");
        std::env::remove_var("OLLAMA_API_KEY");
        std::env::remove_var("OMNI_UTILITY_OPENAI_BASE_URL");
        std::env::remove_var("OMNI_UTILITY_OPENAI_MODEL");
    }

    #[test]
    fn from_spec_preserves_nested_slashes() {
        let or_cfg = ProviderConfig::from_spec("openrouter/google/gemini-2.5-flash").unwrap();
        assert_eq!(or_cfg.provider_kind().unwrap(), ProviderKind::OpenRouter);
        assert_eq!(or_cfg.model, "google/gemini-2.5-flash");

        let oc_cfg = ProviderConfig::from_spec("ollama-cloud/gemma4:31b-cloud").unwrap();
        assert_eq!(oc_cfg.provider_kind().unwrap(), ProviderKind::OllamaCloud);
        assert_eq!(oc_cfg.model, "gemma4:31b-cloud");

        let ll_cfg = ProviderConfig::from_spec("litellm/gpt-5.2").unwrap();
        assert_eq!(ll_cfg.provider_kind().unwrap(), ProviderKind::LiteLlm);
        assert_eq!(ll_cfg.model, "gpt-5.2");

        let gem_cfg = ProviderConfig::from_spec("gemini/gemini-2.5-flash").unwrap();
        assert_eq!(gem_cfg.provider_kind().unwrap(), ProviderKind::Gemini);
        assert_eq!(gem_cfg.model, "gemini-2.5-flash");

        // Non-provider prefix keeps the full model ID intact.
        let bare = ProviderConfig::from_spec("meta-llama/Llama-3.3-70B-Instruct").unwrap();
        assert_eq!(bare.provider_kind().unwrap(), ProviderKind::OllamaLocal);
        assert_eq!(bare.model, "meta-llama/Llama-3.3-70B-Instruct");
    }

    #[test]
    fn debug_redacts_api_key_and_sensitive_headers() {
        let mut cfg = ProviderConfig::new(
            "openrouter",
            "https://openrouter.ai/api/v1",
            "google/gemini-2.5-flash",
            Some("sk-super-secret-value-123".to_owned()),
        );
        cfg.extra_headers.insert(
            "CF-AIG-Authorization".to_owned(),
            "Bearer cf-secret-token-456".to_owned(),
        );
        cfg.extra_headers
            .insert("X-Custom-Token".to_owned(), "tok-secret-789".to_owned());
        cfg.extra_headers
            .insert("X-Title".to_owned(), "Omni Utility".to_owned());

        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("sk-super-secret-value-123"));
        assert!(!dbg.contains("cf-secret-token-456"));
        assert!(!dbg.contains("tok-secret-789"));
        assert!(dbg.contains("[REDACTED]"));
        assert!(dbg.contains("Omni Utility"));
    }

    #[test]
    fn loads_toml_and_yaml_providers_files_with_api_key_env_and_rejects_plaintext() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let dir = temp_dir("config");
        std::env::set_var("TEST_LITELLM_KEY_OMNI", "lt-env-secret");

        let toml_path = dir.join("providers.toml");
        std::fs::write(
            &toml_path,
            r#"
default_provider = "corp-litellm"
fallbacks = ["openrouter/google/gemini-2.5-flash"]

[providers.corp-litellm]
protocol = "litellm"
base_url = "http://127.0.0.1:4000/v1"
model = "gpt-5.2"
api_key_env = "TEST_LITELLM_KEY_OMNI"

[providers.corp-litellm.headers]
HTTP-Referer = "https://omni.local"
X-Empty = ""
"#,
        )
        .unwrap();

        let loaded = load_providers_file(Some(&toml_path)).unwrap().unwrap();
        assert_eq!(loaded.default_provider.as_deref(), Some("corp-litellm"));
        assert_eq!(loaded.fallbacks.len(), 1);

        std::env::set_var("OMNI_UTILITY_PROVIDERS_FILE", &toml_path);
        std::env::set_var("OMNI_UTILITY_LLM_FALLBACKS", "groq, deepseek");
        let chain = resolve_provider_chain(None, None, None, &["mistral".to_owned()]).unwrap();
        assert_eq!(chain[0].provider_kind().unwrap(), ProviderKind::LiteLlm);
        assert_eq!(chain[0].model, "gpt-5.2");
        assert_eq!(chain[0].api_key.as_deref(), Some("lt-env-secret"));
        assert_eq!(
            chain[0]
                .extra_headers
                .get("HTTP-Referer")
                .map(String::as_str),
            Some("https://omni.local")
        );
        assert!(!chain[0].extra_headers.contains_key("X-Empty"));
        assert_eq!(chain[1].provider_kind().unwrap(), ProviderKind::Mistral);
        assert_eq!(chain[2].provider_kind().unwrap(), ProviderKind::Groq);
        assert_eq!(chain[3].provider_kind().unwrap(), ProviderKind::DeepSeek);
        assert_eq!(chain[4].provider_kind().unwrap(), ProviderKind::OpenRouter);
        assert_eq!(chain[4].model, "google/gemini-2.5-flash");

        let yaml_path = dir.join("providers.yaml");
        std::fs::write(
            &yaml_path,
            r#"
default_provider: gemini
providers:
  gemini:
    kind: gemini
    model: gemini-2.5-pro
    api_key_env: TEST_LITELLM_KEY_OMNI
"#,
        )
        .unwrap();
        let yaml_loaded = load_providers_file(Some(&yaml_path)).unwrap().unwrap();
        assert_eq!(yaml_loaded.default_provider.as_deref(), Some("gemini"));
        assert_eq!(
            yaml_loaded.providers["gemini"].model.as_deref(),
            Some("gemini-2.5-pro")
        );

        let bad_toml = r#"
[providers.bad]
kind = "openai"
api_key = "sk-plaintext"
"#;
        assert!(parse_providers_file(bad_toml, "toml").is_err());

        let bad_yaml = r#"
providers:
  bad:
    kind: openai
    api_key: sk-plaintext
"#;
        assert!(parse_providers_file(bad_yaml, "yaml").is_err());

        std::env::remove_var("OMNI_UTILITY_PROVIDERS_FILE");
        std::env::remove_var("OMNI_UTILITY_LLM_FALLBACKS");
        std::env::remove_var("TEST_LITELLM_KEY_OMNI");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn gemini_payload_and_live_mock_roundtrip() {
        let server = spawn_mock_server(|idx, _req| {
            if idx == 0 {
                (
                    200,
                    json!({
                        "candidates": [{
                            "content": {
                                "role": "model",
                                "parts": [{
                                    "functionCall": {
                                        "name": "omni_utility_call",
                                        "args": {"slug": "word-counter", "input": {"text": "xin chao"}}
                                    }
                                }]
                            }
                        }]
                    }),
                )
            } else {
                (
                    200,
                    json!({
                        "candidates": [{
                            "content": {
                                "role": "model",
                                "parts": [{"text": "There are 2 words."}]
                            }
                        }]
                    }),
                )
            }
        });

        let cfg = ProviderConfig::new(
            "gemini",
            format!("{}/v1beta", server.base_url),
            "gemini-2.5-flash",
            Some("gem-secret-key-999".to_owned()),
        );
        let mut messages = vec![
            ChatMessage {
                role: "system".into(),
                content: "Reply concisely.".into(),
                tool_calls: None,
                tool_call_id: None,
            },
            ChatMessage {
                role: "user".into(),
                content: "count words xin chao".into(),
                tool_calls: None,
                tool_call_id: None,
            },
        ];

        let payload = build_gemini_payload(&cfg, &messages);
        assert_eq!(
            payload["systemInstruction"]["parts"][0]["text"],
            "Reply concisely."
        );
        assert_eq!(payload["contents"][0]["role"], "user");
        assert!(payload["tools"][0]["functionDeclarations"]
            .as_array()
            .is_some_and(|a| a.len() == 5));

        let turn1 = chat(&cfg, &messages).await.expect("gemini turn 1");
        assert_eq!(turn1.tool_calls.len(), 1);
        let (call_id, name, args) = &turn1.tool_calls[0];
        assert_eq!(name, "omni_utility_call");
        assert_eq!(args["slug"], "word-counter");

        messages.push(ChatMessage {
            role: "assistant".into(),
            content: String::new(),
            tool_calls: Some(json!([{
                "id": call_id,
                "type": "function",
                "function": {"name": name, "arguments": args}
            }])),
            tool_call_id: None,
        });
        messages.push(ChatMessage {
            role: "tool".into(),
            content: json!({"words": 2}).to_string(),
            tool_calls: None,
            tool_call_id: Some(call_id.clone()),
        });

        let turn2 = chat(&cfg, &messages).await.expect("gemini turn 2");
        assert_eq!(turn2.content, "There are 2 words.");

        let reqs = server.requests.lock().unwrap();
        assert_eq!(reqs.len(), 2);
        assert_eq!(
            reqs[0].path,
            "/v1beta/models/gemini-2.5-flash:generateContent"
        );
        assert_eq!(
            reqs[0].headers.get("x-goog-api-key").map(String::as_str),
            Some("gem-secret-key-999")
        );
        assert_eq!(
            reqs[1].body["contents"][1]["parts"][0]["functionCall"]["name"],
            "omni_utility_call"
        );
        assert_eq!(
            reqs[1].body["contents"][2]["parts"][0]["functionResponse"]["name"],
            "omni_utility_call"
        );
        assert_eq!(
            reqs[1].body["contents"][2]["parts"][0]["functionResponse"]["response"]["words"],
            2
        );
    }

    #[tokio::test]
    async fn azure_openai_uses_api_key_header_and_api_version_query() {
        let server = spawn_mock_server(|_idx, _req| {
            (
                200,
                json!({
                    "choices": [{
                        "message": {"role": "assistant", "content": "ok azure"}
                    }]
                }),
            )
        });

        let mut cfg = ProviderConfig::new(
            "azure-openai",
            format!("{}/openai/deployments/gpt41", server.base_url),
            "gpt-4.1-mini",
            Some("az-secret-key".to_owned()),
        );
        cfg.extra_headers
            .insert("X-Tenant".to_owned(), "omni".to_owned());

        let turn = chat(
            &cfg,
            &[ChatMessage {
                role: "user".into(),
                content: "ping".into(),
                tool_calls: None,
                tool_call_id: None,
            }],
        )
        .await
        .expect("azure chat");
        assert_eq!(turn.content, "ok azure");

        let reqs = server.requests.lock().unwrap();
        assert_eq!(
            reqs[0].path,
            "/openai/deployments/gpt41/chat/completions?api-version=2024-10-21"
        );
        assert_eq!(
            reqs[0].headers.get("api-key").map(String::as_str),
            Some("az-secret-key")
        );
        assert!(!reqs[0].headers.contains_key("authorization"));
        assert_eq!(
            reqs[0].headers.get("x-tenant").map(String::as_str),
            Some("omni")
        );
    }

    #[tokio::test]
    async fn chat_with_fallback_cascades_and_redacts_secrets() {
        let secret = "sk-do-not-leak-this-secret";
        let failing = spawn_mock_server(move |_idx, _req| {
            (503, json!({"error": format!("bad key {secret}")}))
        });
        let healthy = spawn_mock_server(|_idx, _req| {
            (
                200,
                json!({
                    "message": {"role": "assistant", "content": "fallback ok"}
                }),
            )
        });

        let chain = vec![
            ProviderConfig::new(
                "openai",
                failing.base_url.clone(),
                "gpt-4.1-mini",
                Some(secret.to_owned()),
            ),
            ProviderConfig::new(
                "ollama-cloud",
                healthy.base_url.clone(),
                "gemma4:31b-cloud",
                None,
            ),
        ];

        let res = chat_with_fallback(
            &chain,
            &[ChatMessage {
                role: "user".into(),
                content: "hi".into(),
                tool_calls: None,
                tool_call_id: None,
            }],
        )
        .await
        .expect("fallback succeeds");

        assert_eq!(res.attempts, 2);
        assert_eq!(res.provider_kind, "ollama-cloud");
        assert_eq!(res.model, "gemma4:31b-cloud");
        assert_eq!(res.turn.content, "fallback ok");
        assert_eq!(res.fallback_errors.len(), 1);
        assert!(!res.fallback_errors[0].contains(secret));
        assert!(res.fallback_errors[0].contains("[REDACTED]"));
        assert_eq!(healthy.count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn env_provider_overrides_file_default_and_header_drops_unset_var() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir =
            std::env::temp_dir().join(format!("omni-providers-precedence-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let cfg_path = dir.join("providers.toml");
        std::fs::write(
            &cfg_path,
            r#"
default_provider = "ollama"
[providers.ollama]
model = "gemma4:31b-cloud"
[providers.cloudflare]
base_url = "https://gateway.ai.cloudflare.com/v1/acc/gw/compat"
[providers.cloudflare.headers]
cf-aig-authorization = "Bearer ${OMNI_TEST_UNSET_CF_AIG_TOKEN_999}"
"#,
        )
        .unwrap();
        let prev_file = std::env::var_os("OMNI_UTILITY_PROVIDERS_FILE");
        let prev_llm = std::env::var_os("OMNI_UTILITY_LLM_PROVIDER");
        std::env::remove_var("OMNI_TEST_UNSET_CF_AIG_TOKEN_999");
        std::env::set_var("OMNI_UTILITY_PROVIDERS_FILE", &cfg_path);
        std::env::set_var("OMNI_UTILITY_LLM_PROVIDER", "cloudflare-ai-gateway");

        let chain = resolve_provider_chain(None, None, None, &[]).expect("resolve chain");
        if let Some(v) = prev_file {
            std::env::set_var("OMNI_UTILITY_PROVIDERS_FILE", v);
        } else {
            std::env::remove_var("OMNI_UTILITY_PROVIDERS_FILE");
        }
        if let Some(v) = prev_llm {
            std::env::set_var("OMNI_UTILITY_LLM_PROVIDER", v);
        } else {
            std::env::remove_var("OMNI_UTILITY_LLM_PROVIDER");
        }
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(chain[0].kind, "cloudflare");
        assert!(
            !chain[0].extra_headers.contains_key("cf-aig-authorization"),
            "header referencing unset env var must be omitted, got {:?}",
            chain[0].extra_headers
        );
    }

    #[test]
    fn system1_file_config_rejects_plaintext_and_fast_tier_isolates_cloud_key() {
        let bad = r#"
default_provider = "ollama"
[system1]
decision_provider = "ollama"
api_key = "sk-should-be-rejected"
"#;
        assert!(
            parse_providers_file(bad, "toml").is_err(),
            "plaintext api_key inside [system1] must be rejected"
        );
        let bad_yaml = "system1:\n  decision_api_key: secret\n";
        assert!(
            parse_providers_file(bad_yaml, "yaml").is_err(),
            "plaintext decision_api_key inside YAML system1 must be rejected"
        );

        let good = r#"
default_provider = "openai"
fast_provider = "ollama/qwen3:1.7b"
fast_timeout_secs = 12
[system1]
embedding_provider = "ollama"
embedding_model = "embeddinggemma-2:740m"
decision_provider = "auto"
decision_endpoint = "http://127.0.0.1:11434"
decision_min_confidence = 0.72
decision_timeout_ms = 1800
"#;
        let parsed = parse_providers_file(good, "toml").expect("valid providers TOML");
        assert_eq!(parsed.fast_provider.as_deref(), Some("ollama/qwen3:1.7b"));
        assert_eq!(parsed.fast_timeout_secs, Some(12));
        let s1 = parsed.system1.expect("[system1] parsed");
        assert_eq!(s1.decision_provider.as_deref(), Some("auto"));
        assert_eq!(s1.decision_timeout_ms, Some(1800));

        // Credential isolation: local fast model specified without provider never inherits cloud key.
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev_file = std::env::var_os("OMNI_UTILITY_PROVIDERS_FILE");
        let prev_fp = std::env::var_os("OMNI_UTILITY_FAST_PROVIDER");
        let prev_fm = std::env::var_os("OMNI_UTILITY_FAST_MODEL");
        std::env::remove_var("OMNI_UTILITY_PROVIDERS_FILE");
        std::env::remove_var("OMNI_UTILITY_FAST_PROVIDER");
        std::env::remove_var("OMNI_UTILITY_FAST_MODEL");
        let primary = ProviderConfig::new(
            "openai",
            "https://api.openai.com/v1",
            "gpt-4.1-mini",
            Some("sk-cloud-secret-never-send-local".to_owned()),
        );
        let fast = resolve_fast_provider(None, Some("qwen3:1.7b"), Some(&primary))
            .expect("resolve fast")
            .expect("fast config present");
        assert_eq!(fast.kind, "ollama");
        assert_eq!(fast.base_url, "http://127.0.0.1:11434");
        assert_eq!(fast.model, "qwen3:1.7b");
        assert!(fast.api_key.is_none());

        // Same config as primary returns None.
        let same = resolve_fast_provider(Some("openai"), Some("gpt-4.1-mini"), Some(&primary))
            .expect("resolve same");
        assert!(same.is_none());

        if let Some(v) = prev_file {
            std::env::set_var("OMNI_UTILITY_PROVIDERS_FILE", v);
        }
        if let Some(v) = prev_fp {
            std::env::set_var("OMNI_UTILITY_FAST_PROVIDER", v);
        }
        if let Some(v) = prev_fm {
            std::env::set_var("OMNI_UTILITY_FAST_MODEL", v);
        }
    }
}
