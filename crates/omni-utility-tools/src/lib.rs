//! Native implementations of the 522 Omni Utility Kit tools.
#![forbid(unsafe_code)]

pub mod business;
pub mod calc;
pub mod common;
pub mod crypto;
pub mod data;
pub mod design;
pub mod dev;
pub mod file;
pub mod image;
pub mod media;
pub mod pdf;
pub mod qr_pro;
pub mod schemas;
pub mod text;

use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Canonical ordered list of tool dispatch modules.
pub const MODULE_NAMES: &[&str] = &[
    "image", "text", "calc", "dev", "pdf", "data", "design", "file", "media", "business",
];

type ModuleFn = fn(&str, &Value, &ExecuteOptions) -> Result<ToolOutput>;

static DISPATCH_MAP: LazyLock<HashMap<&'static str, (&'static str, ModuleFn)>> =
    LazyLock::new(|| {
        let mut map = HashMap::with_capacity(550);
        let modules: [(&'static str, &'static [&'static str], ModuleFn); 10] = [
            ("image", image::SLUGS, image::run),
            ("text", text::SLUGS, text::run),
            ("calc", calc::SLUGS, calc::run),
            ("dev", dev::SLUGS, dev::run),
            ("pdf", pdf::SLUGS, pdf::run),
            ("data", data::SLUGS, data::run),
            ("design", design::SLUGS, design::run),
            ("file", file::SLUGS, file::run),
            ("media", media::SLUGS, media::run),
            ("business", business::SLUGS, business::run),
        ];
        for (module, slugs, func) in modules {
            for &slug in slugs {
                map.insert(slug, (module, func));
            }
        }
        map
    });

/// Return the owning module name for a tool slug, if implemented.
#[must_use]
pub fn module_for_slug(slug: &str) -> Option<&'static str> {
    DISPATCH_MAP.get(slug).map(|(module, _)| *module)
}

/// Return all slugs implemented by `module`.
#[must_use]
pub fn slugs_for_module(module: &str) -> &'static [&'static str] {
    match module {
        "image" => image::SLUGS,
        "text" => text::SLUGS,
        "calc" => calc::SLUGS,
        "dev" => dev::SLUGS,
        "pdf" => pdf::SLUGS,
        "data" => data::SLUGS,
        "design" => design::SLUGS,
        "file" => file::SLUGS,
        "media" => media::SLUGS,
        "business" => business::SLUGS,
        _ => &[],
    }
}

/// True when the tool performs outbound network I/O (`http-request`).
#[must_use]
pub fn is_network_slug(slug: &str) -> bool {
    slug == "http-request"
}

/// True when the tool is non-deterministic (generators, RNG, keygen, encryption IVs, or wall-clock tools).
#[must_use]
pub fn is_nondeterministic_slug(slug: &str) -> bool {
    matches!(
        slug,
        // dev: random / UUID / keygen / clock-dependent
        "keypair-generator"
            | "rsa-key-generator"
            | "ssh-key-generator"
            | "random-string-generator"
            | "secret-key-generator"
            | "nanoid-generator"
            | "uuid-generator"
            | "random-base64"
            | "random-hex"
            | "current-unix-timestamp"
            | "totp-generator"
            | "jwt-generator"
            | "jwt-security-checker"
            | "cron-explainer"
            // file: random passwords/passphrases/PINs & random-salt/nonce encryption
            | "passphrase-generator"
            | "pin-generator"
            | "password-generator"
            | "encrypt-file"
            // calc: random generators & clock-dependent date/timer tools
            | "random-wheel"
            | "random-number-generator"
            | "dice-roller"
            | "random-name-generator"
            | "random-color-generator"
            | "age-calculator"
            | "relative-time-formatter"
            | "stopwatch"
            | "countdown-timer"
            | "event-countdown"
            | "world-clock"
            // data: mock generators
            | "mock-data-generator"
            | "mock-csv-generator"
            | "mock-json-generator"
            // text: random-salt/nonce encryption & shuffle
            | "encrypt-text"
            | "shuffle-lines"
            // media: white noise RNG
            | "noise-generator"
            // pdf: random file ID encryption & current-date stamp
            | "protect-pdf"
            | "restrict-pdf-permissions"
            | "change-pdf-password"
            | "pdf-date-stamp"
    )
}

/// Execute a tool by slug.
pub fn execute(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    if omni_utility_core::get(slug).is_none() {
        return Err(ToolError::new(
            ErrorCode::NotFound,
            format!("unknown tool `{slug}`"),
        ));
    }
    let out = dispatch(slug, input, opts)?;
    let serialized = serde_json::to_vec(&out.result)
        .map_err(|e| ToolError::new(ErrorCode::Internal, format!("serialize: {e}")))?;
    if serialized.len() > opts.max_output_bytes {
        return Err(ToolError::new(
            ErrorCode::TooLarge,
            "result exceeds maximum output size",
        ));
    }
    let total_artifact_bytes: usize = out
        .artifacts
        .iter()
        .try_fold(0usize, |acc, a| acc.checked_add(a.bytes.len()))
        .unwrap_or(usize::MAX);
    if total_artifact_bytes > opts.max_total_artifact_bytes {
        return Err(ToolError::new(
            ErrorCode::TooLarge,
            "total output artifact size exceeds limit",
        ));
    }
    Ok(out)
}

fn dispatch(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    if let Some((_, func)) = DISPATCH_MAP.get(slug) {
        return func(slug, input, opts);
    }
    Err(ToolError::new(
        ErrorCode::UnsupportedFormat,
        format!("no handler registered for `{slug}`"),
    ))
}

/// True when a slug has a dedicated handler (used by the coverage test).
#[must_use]
pub fn is_implemented(slug: &str) -> bool {
    DISPATCH_MAP.contains_key(slug)
}
