use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gap_core::config::{GapConfig, Profile};
use gap_core::context::{Budget, Principal, PrincipalKind, RequestContext, TraceCtx};
use gap_core::ids::TenantId;
use gap_core::traits::GraphqlRequest;
use gap_core::transport_mode::{LocalIpcModeConfig, TransportOrigin};
use gap_server::assemble::ServerFile;
#[cfg(unix)]
use gap_server::local_ipc::LocalIpcClient;
use gap_server::run::{init_tracing_with_redactor, serve_stdio, Shutdown};
use gap_server::Uuid;
use omni_utility_core::{
    matches_category, registry, sanitize_filename, Artifact, ExecuteOptions, MAX_BATCH_SIZE,
};
#[cfg(unix)]
use omni_utility_gap::serve_ngc_uds_with_ready;
use omni_utility_gap::{
    build_ngc_connector_default, build_omni_utility_gateway, decide_approval_mutation,
    default_local_ipc_socket, default_ngc_uds_socket, extract_pending_approvals, run_doctor,
    serve_ngc_stdio, CheckStatus, OmniUtilityArtifactStore, PENDING_APPROVALS_QUERY,
};

fn main() {
    load_env_file();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "list" {
        list(&args);
        return;
    }
    match args[0].as_str() {
        "describe" => describe(args.get(1).map(String::as_str)),
        "run" => run(&args),
        "batch" => batch(&args),
        "system1" => system1(&args),
        "providers" => providers_cmd(&args),
        "ask" => ask(&args),
        "exec" => exec_gapql(&args),
        "doctor" => doctor_cmd(&args),
        "search" => search_cmd(&args),
        "decide" => decide_cmd(&args),
        "schema" => schema_cmd(&args),
        "approvals" => approvals_cmd(&args),
        "mcp" => mcp_cmd(&args),
        "ngc" => ngc_cmd(&args),
        "hub" => hub_cmd(&args),
        "--help" | "-h" | "help" => print_usage(),
        other => {
            eprintln!("unknown command: {other}");
            print_usage();
            std::process::exit(2);
        }
    }
}

fn print_usage() {
    eprintln!(
        "usage:\n  \
         omni-utility list [--category CAT] [--json]\n  \
         omni-utility describe <slug>\n  \
         omni-utility run <slug> [--input JSON | --in FILE | --stdin] [--out DIR]\n  \
         omni-utility batch --file JSON [--out DIR]\n  \
         omni-utility system1 [status|build|discover [--url URL]|probe [--provider P] [--endpoint URL] [--model M]|route ...|decide --state TEXT --question TEXT --option KEY=DESC --option KEY=DESC [--provider P] [--endpoint URL] [--model M]]\n  \
         omni-utility providers [list|check] [--json]\n  \
         omni-utility ask [--provider PRESET|PROVIDER/MODEL] [--model M] [--base-url URL] [--fast-provider SPEC] [--fast-model M] [--fallback SPEC1,SPEC2] [--laya-provider P] [--laya-url URL] [--laya-model M] [--max-turns N] [--out DIR] [--via-gap] [--socket PATH] [--framing auto|json|binary] [--config PATH] [--no-daemon] <question>\n  \
         omni-utility doctor [--config PATH] [--json]\n  \
         omni-utility search <query> [--first N] [--socket PATH] [--framing auto|json|binary] [--config PATH] [--no-daemon]\n  \
         omni-utility decide --state <JSON|@FILE> --questions <JSON|@FILE> [--socket PATH] [--framing auto|json|binary] [--config PATH] [--no-daemon]\n  \
         omni-utility schema [--branch ID] [--socket PATH] [--framing auto|json|binary] [--config PATH] [--no-daemon]\n  \
         omni-utility approvals (list | decide --task ID --approval ID --decision APPROVE|DENY [--note TEXT]) [--socket PATH] [--framing auto|json|binary] [--config PATH] [--no-daemon]\n  \
         omni-utility exec ('<gapql>' [--vars JSON] | --batch FILE | --pipelined FILE) [--socket PATH] [--framing auto|json|binary] [--config PATH] [--no-daemon]\n  \
         omni-utility mcp --stdio [--config PATH]\n  \
         omni-utility ngc (--stdio | --uds [PATH]) [--module all|text|image|pdf|calc|dev|data|design|file|media|business|meta|net] [--blob-dir DIR]\n  \
         omni-utility hub start [--socket PATH] [--config PATH] | status [--socket PATH] | stop [--socket PATH]"
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum FramingMode {
    #[default]
    Auto,
    Json,
    Binary,
}

impl FramingMode {
    fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "json" | "ndjson" => Ok(Self::Json),
            "binary" | "gapb" => Ok(Self::Binary),
            other => Err(format!(
                "invalid --framing value `{other}` (expected auto, json, or binary)"
            )),
        }
    }
}

fn strip_matching_quotes(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        &raw[1..raw.len() - 1]
    } else {
        raw
    }
}

fn load_env_file() {
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let path = PathBuf::from(home).join(".omnienc/env");
    let Ok(raw) = std::fs::read_to_string(path) else {
        return;
    };
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").map_or(line, str::trim_start);
        let Some((raw_key, raw_value)) = line.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        if key.is_empty() || key.contains('\0') {
            continue;
        }
        if std::env::var_os(key).is_none() {
            let value = strip_matching_quotes(raw_value.trim());
            std::env::set_var(key, value);
        }
    }
}

fn validate_artifact_filename(raw: &str) -> Result<String, String> {
    let clean = sanitize_filename(raw);
    if clean.is_empty()
        || clean == "."
        || clean == ".."
        || clean.contains('/')
        || clean.contains('\\')
        || clean.contains("..")
    {
        return Err(format!("unsafe artifact filename `{raw}`"));
    }
    let mut comps = Path::new(&clean).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => Ok(clean),
        _ => Err(format!("invalid artifact filename components `{raw}`")),
    }
}

fn write_artifacts(out_dir: &Path, artifacts: &[Artifact]) -> Result<(), String> {
    if artifacts.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("cannot create output directory {}: {e}", out_dir.display()))?;
    for a in artifacts {
        let clean = validate_artifact_filename(&a.filename)?;
        let target = out_dir.join(&clean);
        if target.parent() != Some(out_dir) {
            return Err(format!(
                "artifact `{}` escaped output directory `{}`",
                a.filename,
                out_dir.display()
            ));
        }
        if let Ok(meta) = std::fs::symlink_metadata(&target) {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "refusing to write artifact through symlink `{}`",
                    target.display()
                ));
            }
        }
        if let Err(e) = std::fs::write(&target, &a.bytes) {
            return Err(format!(
                "artifact {clean} {} {} bytes (write failed: {e})",
                a.mime,
                a.bytes.len()
            ));
        }
        eprintln!(
            "artifact {} ({} bytes) -> {}",
            a.mime,
            a.bytes.len(),
            target.display()
        );
    }
    Ok(())
}

fn parse_flag_value(args: &[String], flag: &str) -> Result<Option<String>, String> {
    let prefix = format!("{flag}=");
    for (i, arg) in args.iter().enumerate() {
        if let Some(val) = arg.strip_prefix(&prefix) {
            return Ok(Some(val.to_owned()));
        }
        if arg == flag {
            let Some(val) = args.get(i + 1) else {
                return Err(format!("{flag} requires a value"));
            };
            return Ok(Some(val.clone()));
        }
    }
    Ok(None)
}

fn list(args: &[String]) {
    let json = args.iter().any(|a| a == "--json");
    let cat = match parse_flag_value(args, "--category") {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    if json {
        let items: Vec<_> = registry()
            .values()
            .filter(|m| cat.as_deref().is_none_or(|c| matches_category(m, c)))
            .map(|m| {
                serde_json::json!({
                    "slug": m.slug,
                    "name": m.name,
                    "category": m.category,
                    "categories": m.categories,
                    "description": m.description
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&items).unwrap_or_default()
        );
    } else {
        for m in registry().values() {
            if cat.as_deref().is_some_and(|c| !matches_category(m, c)) {
                continue;
            }
            println!("{:<40} {}", m.slug, m.name);
        }
    }
}

fn describe(slug: Option<&str>) {
    let Some(slug) = slug else {
        eprintln!("describe needs a slug");
        std::process::exit(2);
    };
    match omni_utility_agent::describe(slug) {
        Ok(val) => println!("{}", serde_json::to_string_pretty(&val).unwrap_or_default()),
        Err(_) => {
            eprintln!("unknown slug: {slug}");
            std::process::exit(1);
        }
    }
}

fn batch(args: &[String]) {
    let path = match parse_flag_value(args, "--file") {
        Ok(Some(p)) => p,
        Ok(None) => {
            eprintln!("batch needs --file calls.json");
            std::process::exit(2);
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let out_dir = match parse_flag_value(args, "--out") {
        Ok(v) => v.map(PathBuf::from),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        eprintln!("cannot read {path}: {e}");
        std::process::exit(2);
    });
    let value: serde_json::Value = serde_json::from_str(&raw).unwrap_or_else(|e| {
        eprintln!("invalid JSON: {e}");
        std::process::exit(2);
    });
    let calls = value
        .get("calls")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .or_else(|| value.as_array().cloned())
        .unwrap_or_default();
    let opts = ExecuteOptions::local_cli();
    let mut out = Vec::new();
    for call in calls.into_iter().take(MAX_BATCH_SIZE) {
        let slug = call
            .get("slug")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let input = call
            .get("input")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({}));
        match omni_utility_tools::execute(slug, &input, &opts) {
            Ok(res) => {
                if let Some(ref dir) = out_dir {
                    if let Err(e) = write_artifacts(dir, &res.artifacts) {
                        eprintln!("{e}");
                        std::process::exit(1);
                    }
                }
                out.push(serde_json::json!({
                    "slug": slug,
                    "ok": true,
                    "result": res.result,
                    "artifacts": res.artifacts.iter().map(|a| serde_json::json!({
                        "filename": a.filename,
                        "mime": a.mime,
                        "bytes": a.bytes.len()
                    })).collect::<Vec<_>>()
                }));
            }
            Err(e) => {
                out.push(serde_json::json!({"slug": slug, "ok": false, "error": e}));
                break;
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
}

fn is_loopback_url(url: &str) -> bool {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .unwrap_or(trimmed);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or("")
    };
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

fn parse_laya_provider_strict(
    raw: &str,
) -> Result<omni_utility_agent::LayaDecisionProvider, String> {
    let trimmed = raw.trim();
    if !omni_utility_agent::LayaDecisionProvider::is_known_str(trimmed) {
        return Err(format!(
            "unsupported decision provider `{trimmed}` (expected disabled, auto, ollama, laya_serve, vega, receptron_laya, jev, jev_lts, gemini_decisions, gemini_decision_1, or laya_candle)"
        ));
    }
    Ok(omni_utility_agent::LayaDecisionProvider::parse(trimmed))
}

fn env_is_set(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| !v.trim().is_empty())
}

fn providers_cmd(args: &[String]) {
    let mut mode = "list";
    let mut as_json = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "list" => {
                mode = "list";
                i += 1;
            }
            "check" => {
                mode = "check";
                i += 1;
            }
            "--json" => {
                as_json = true;
                i += 1;
            }
            "-h" | "--help" => {
                eprintln!("usage: omni-utility providers [list|check] [--json]");
                return;
            }
            other => {
                eprintln!("unknown option or subcommand for providers: {other}");
                eprintln!("usage: omni-utility providers [list|check] [--json]");
                std::process::exit(2);
            }
        }
    }

    let presets = omni_utility_agent::list_provider_presets();
    let rows: Vec<serde_json::Value> = presets
        .iter()
        .map(|p| {
            let api_key_set = p.api_key_envs.iter().any(|k| env_is_set(k));
            let configured = !p.requires_api_key || api_key_set;
            serde_json::json!({
                "id": p.id,
                "aliases": p.aliases,
                "label": p.label,
                "category": p.category,
                "wire_protocol": p.wire_protocol.canonical_name(),
                "default_base_url": p.default_base_url,
                "default_model": p.default_model,
                "api_key_envs": p.api_key_envs,
                "requires_api_key": p.requires_api_key,
                "api_key_set": api_key_set,
                "configured": configured,
            })
        })
        .collect();

    if mode == "check" {
        let (active_chain, chain_error) =
            match omni_utility_agent::resolve_provider_chain(None, None, None, &[]) {
                Ok(chain) => {
                    let entries: Vec<serde_json::Value> = chain
                        .iter()
                        .map(|c| {
                            serde_json::json!({
                                "kind": c.kind,
                                "base_url": c.base_url,
                                "model": c.model,
                                "api_key_configured": c.api_key.is_some(),
                                "extra_headers_count": c.extra_headers.len(),
                                "api_version": c.api_version,
                            })
                        })
                        .collect();
                    (entries, None)
                }
                Err(e) => (Vec::new(), Some(e)),
            };
        let decision_cfg = omni_utility_agent::LayaDecisionConfig::from_env();
        let s1_decision = serde_json::json!({
            "provider": decision_cfg.provider.canonical_name(),
            "endpoint": decision_cfg.endpoint,
            "model": decision_cfg.model,
            "min_confidence": decision_cfg.min_confidence,
            "max_len": decision_cfg.max_len,
            "timeout_ms": decision_cfg.timeout_ms,
            "allow_loopback": decision_cfg.allow_loopback,
            "api_key_configured": decision_cfg.api_key.is_some(),
        });

        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "count": rows.len(),
                    "providers": rows,
                    "active_chain": active_chain,
                    "chain_error": chain_error,
                    "system1_decision": s1_decision,
                }))
                .unwrap_or_default()
            );
        } else {
            println!("AI providers & gateways ({} presets):", presets.len());
            println!(
                "  {:<14} {:<8} {:<18} {:<30} {:<10} API KEY ENVS",
                "ID", "CAT", "PROTOCOL", "DEFAULT MODEL", "READY"
            );
            for (p, row) in presets.iter().zip(&rows) {
                let ready = if row["configured"].as_bool().unwrap_or(false) {
                    "yes"
                } else {
                    "no"
                };
                println!(
                    "  {:<14} {:<8} {:<18} {:<30} {:<10} {}",
                    p.id,
                    p.category,
                    p.wire_protocol.canonical_name(),
                    p.default_model,
                    ready,
                    p.api_key_envs.join(", ")
                );
            }
            println!("\nActive resolved chain:");
            if let Some(err) = &chain_error {
                println!("  error: {err}");
            } else {
                for (idx, entry) in active_chain.iter().enumerate() {
                    println!(
                        "  [{}] {} model={} base_url={} api_key_configured={}",
                        idx + 1,
                        entry["kind"].as_str().unwrap_or(""),
                        entry["model"].as_str().unwrap_or(""),
                        entry["base_url"].as_str().unwrap_or(""),
                        entry["api_key_configured"].as_bool().unwrap_or(false)
                    );
                }
            }
            println!("\nSystem-1 decision router:");
            println!(
                "  provider={} endpoint={} model={} min_confidence={} max_len={} timeout_ms={} allow_loopback={} api_key_configured={}",
                decision_cfg.provider.canonical_name(),
                if decision_cfg.endpoint.is_empty() {
                    "-"
                } else {
                    &decision_cfg.endpoint
                },
                decision_cfg.model.as_deref().unwrap_or("-"),
                decision_cfg
                    .min_confidence
                    .map_or_else(|| "-".to_owned(), |v| format!("{v:.2}")),
                decision_cfg
                    .max_len
                    .map_or_else(|| "-".to_owned(), |v| v.to_string()),
                decision_cfg.timeout_ms,
                decision_cfg.allow_loopback,
                decision_cfg.api_key.is_some()
            );
        }
        if chain_error.is_some() {
            std::process::exit(1);
        }
        return;
    }

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "count": rows.len(),
                "providers": rows,
            }))
            .unwrap_or_default()
        );
    } else {
        println!("AI providers & gateways ({} presets):", presets.len());
        println!(
            "  {:<14} {:<8} {:<18} {:<30} {:<10} API KEY ENVS",
            "ID", "CAT", "PROTOCOL", "DEFAULT MODEL", "READY"
        );
        for (p, row) in presets.iter().zip(&rows) {
            let ready = if row["configured"].as_bool().unwrap_or(false) {
                "yes"
            } else {
                "no"
            };
            println!(
                "  {:<14} {:<8} {:<18} {:<30} {:<10} {}",
                p.id,
                p.category,
                p.wire_protocol.canonical_name(),
                p.default_model,
                ready,
                p.api_key_envs.join(", ")
            );
        }
    }
}

fn system1_decide_cmd(args: &[String]) {
    let mut state: Option<String> = None;
    let mut question: Option<String> = None;
    let mut options: Vec<(String, String)> = Vec::new();
    let mut provider_raw: Option<String> = None;
    let mut endpoint_raw: Option<String> = None;
    let mut model_raw: Option<String> = None;

    let mut i = 2;
    while i < args.len() {
        let arg = &args[i];
        let mut take_val = |flag: &str| -> String {
            let Some(v) = args.get(i + 1) else {
                eprintln!("{flag} requires a value");
                std::process::exit(2);
            };
            i += 2;
            v.clone()
        };
        if let Some(v) = arg.strip_prefix("--state=") {
            state = Some(v.to_owned());
            i += 1;
        } else if arg == "--state" {
            state = Some(take_val("--state"));
        } else if let Some(v) = arg.strip_prefix("--question=") {
            question = Some(v.to_owned());
            i += 1;
        } else if arg == "--question" {
            question = Some(take_val("--question"));
        } else if let Some(v) = arg.strip_prefix("--option=") {
            let Some((k, desc)) = v.split_once('=') else {
                eprintln!("--option must be formatted as KEY=DESC (got `{v}`)");
                std::process::exit(2);
            };
            if k.trim().is_empty() {
                eprintln!("--option key must not be empty");
                std::process::exit(2);
            }
            options.push((k.trim().to_owned(), desc.trim().to_owned()));
            i += 1;
        } else if arg == "--option" {
            let raw = take_val("--option");
            let Some((k, desc)) = raw.split_once('=') else {
                eprintln!("--option must be formatted as KEY=DESC (got `{raw}`)");
                std::process::exit(2);
            };
            if k.trim().is_empty() {
                eprintln!("--option key must not be empty");
                std::process::exit(2);
            }
            options.push((k.trim().to_owned(), desc.trim().to_owned()));
        } else if let Some(v) = arg.strip_prefix("--provider=") {
            provider_raw = Some(v.to_owned());
            i += 1;
        } else if arg == "--provider" {
            provider_raw = Some(take_val("--provider"));
        } else if let Some(v) = arg.strip_prefix("--endpoint=") {
            endpoint_raw = Some(v.to_owned());
            i += 1;
        } else if arg == "--endpoint" {
            endpoint_raw = Some(take_val("--endpoint"));
        } else if let Some(v) = arg.strip_prefix("--model=") {
            model_raw = Some(v.to_owned());
            i += 1;
        } else if arg == "--model" {
            model_raw = Some(take_val("--model"));
        } else {
            eprintln!("unknown option for system1 decide: {arg}");
            std::process::exit(2);
        }
    }

    let (Some(state), Some(question)) = (state, question) else {
        eprintln!(
            "usage: omni-utility system1 decide --state <TEXT> --question <TEXT> --option <KEY=DESC> [--option ...] [--provider <P>] [--endpoint <URL>] [--model <M>]"
        );
        std::process::exit(2);
    };
    if options.len() < 2 {
        eprintln!("system1 decide requires at least 2 --option KEY=DESC arguments");
        std::process::exit(2);
    }

    let mut decision_cfg = omni_utility_agent::LayaDecisionConfig::from_env();
    if let Err(msg) = apply_laya_overrides(
        &mut decision_cfg,
        provider_raw.as_deref(),
        endpoint_raw.as_deref(),
        model_raw.as_deref(),
    ) {
        eprintln!("{msg}");
        std::process::exit(2);
    }
    if decision_cfg.provider == omni_utility_agent::LayaDecisionProvider::Disabled {
        eprintln!(
            "system1 decide requires a decision provider (pass --provider laya_serve|vega|laya_candle|jev_lts|gemini_decisions or set OMNI_UTILITY_S1_DECISION_PROVIDER)"
        );
        std::process::exit(2);
    }

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let router = omni_utility_agent::LayaDecisionRouter::new(decision_cfg);
    match rt.block_on(router.evaluate_custom_question(&state, &question, &options)) {
        Ok(val) => println!("{}", serde_json::to_string_pretty(&val).unwrap_or_default()),
        Err(e) => {
            eprintln!("system1 decide failed: {e}");
            std::process::exit(1);
        }
    }
}

fn apply_laya_overrides(
    cfg: &mut omni_utility_agent::LayaDecisionConfig,
    provider_raw: Option<&str>,
    endpoint_raw: Option<&str>,
    model_raw: Option<&str>,
) -> Result<(), String> {
    if let Some(raw) = provider_raw.map(str::trim).filter(|s| !s.is_empty()) {
        let parsed = parse_laya_provider_strict(raw)?;
        let switched = parsed != cfg.provider;
        cfg.provider = parsed;
        if endpoint_raw.is_none() {
            cfg.endpoint = parsed.default_endpoint().to_owned();
        }
        if switched {
            if model_raw.is_none() {
                cfg.model = if matches!(
                    raw.to_ascii_lowercase().as_str(),
                    "vega" | "laya_vega" | "laya-vega"
                ) {
                    Some("vega".to_owned())
                } else {
                    None
                };
            }
            cfg.api_key = std::env::var("OMNI_UTILITY_LAYA_API_KEY")
                .or_else(|_| std::env::var("LAYA_API_KEY"))
                .or_else(|_| std::env::var("OMNI_UTILITY_S1_DECISION_API_KEY"))
                .or_else(|_| {
                    if matches!(
                        parsed,
                        omni_utility_agent::LayaDecisionProvider::GeminiDecisions
                            | omni_utility_agent::LayaDecisionProvider::GeminiDecision1
                    ) {
                        std::env::var("GEMINI_API_KEY")
                    } else {
                        Err(std::env::VarError::NotPresent)
                    }
                })
                .ok()
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty());
        } else if model_raw.is_none()
            && matches!(
                raw.to_ascii_lowercase().as_str(),
                "vega" | "laya_vega" | "laya-vega"
            )
        {
            cfg.model = Some("vega".to_owned());
        }
    }
    if let Some(url) = endpoint_raw.map(str::trim).filter(|s| !s.is_empty()) {
        cfg.endpoint = url.to_owned();
        if cfg.provider == omni_utility_agent::LayaDecisionProvider::Disabled {
            cfg.provider = omni_utility_agent::LayaDecisionProvider::LayaServe;
        }
    }
    if let Some(m) = model_raw.map(str::trim).filter(|s| !s.is_empty()) {
        cfg.model = Some(m.to_owned());
    }
    cfg.allow_loopback = is_loopback_url(&cfg.endpoint)
        || std::env::var("OMNI_UTILITY_LAYA_ALLOW_LOOPBACK").is_ok_and(|v| v == "1");
    Ok(())
}

fn system1(args: &[String]) {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let cfg = omni_utility_agent::System1Config::from_env();
    let s1 = omni_utility_agent::System1::new(cfg.clone());
    match args.get(1).map(String::as_str) {
        Some("build") => match rt.block_on(s1.build_cache()) {
            Ok(n) => println!(
                "{}",
                serde_json::json!({"built": n, "model": cfg.model, "cache": cfg.cache_path})
            ),
            Err(e) => {
                eprintln!("system1 build failed: {e}");
                std::process::exit(1);
            }
        },
        Some("discover") => {
            let mut url = omni_utility_agent::DEFAULT_OLLAMA_DECISION_ENDPOINT.to_owned();
            let mut i = 2;
            while i < args.len() {
                if let Some(v) = args[i].strip_prefix("--url=") {
                    url = v.to_owned();
                    i += 1;
                } else if args[i] == "--url" {
                    let Some(v) = args.get(i + 1) else {
                        eprintln!("--url requires a value");
                        std::process::exit(2);
                    };
                    url = v.clone();
                    i += 2;
                } else {
                    eprintln!("unknown option for system1 discover: {}", args[i]);
                    std::process::exit(2);
                }
            }
            match omni_utility_agent::discover_ollama_decision_models(
                &url,
                std::time::Duration::from_millis(2_000),
            ) {
                Ok(models) => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "base_url": omni_utility_agent::normalize_ollama_base_url(&url),
                            "count": models.len(),
                            "models": models,
                        }))
                        .unwrap_or_default()
                    );
                }
                Err(e) => {
                    eprintln!("system1 discover failed: {e}");
                    std::process::exit(1);
                }
            }
        }
        Some("probe") => {
            let mut provider_raw: Option<String> = None;
            let mut endpoint_raw: Option<String> = None;
            let mut model_raw: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                let arg = &args[i];
                let mut take_val = |flag: &str| -> String {
                    let Some(v) = args.get(i + 1) else {
                        eprintln!("{flag} requires a value");
                        std::process::exit(2);
                    };
                    i += 2;
                    v.clone()
                };
                if let Some(v) = arg.strip_prefix("--provider=") {
                    provider_raw = Some(v.to_owned());
                    i += 1;
                } else if arg == "--provider" {
                    provider_raw = Some(take_val("--provider"));
                } else if let Some(v) = arg.strip_prefix("--endpoint=") {
                    endpoint_raw = Some(v.to_owned());
                    i += 1;
                } else if arg == "--endpoint" {
                    endpoint_raw = Some(take_val("--endpoint"));
                } else if let Some(v) = arg.strip_prefix("--model=") {
                    model_raw = Some(v.to_owned());
                    i += 1;
                } else if arg == "--model" {
                    model_raw = Some(take_val("--model"));
                } else {
                    eprintln!("unknown option for system1 probe: {arg}");
                    std::process::exit(2);
                }
            }
            let mut decision_cfg = omni_utility_agent::LayaDecisionConfig::from_env();
            if let Err(msg) = apply_laya_overrides(
                &mut decision_cfg,
                provider_raw.as_deref(),
                endpoint_raw.as_deref(),
                model_raw.as_deref(),
            ) {
                eprintln!("{msg}");
                std::process::exit(2);
            }
            if decision_cfg.provider == omni_utility_agent::LayaDecisionProvider::Disabled {
                eprintln!(
                    "system1 probe requires a decision provider (pass --provider auto|ollama|laya_serve|vega|laya_candle|jev_lts|gemini_decisions or set OMNI_UTILITY_S1_DECISION_PROVIDER)"
                );
                std::process::exit(2);
            }
            let router = omni_utility_agent::LayaDecisionRouter::new(decision_cfg);
            match rt.block_on(router.probe_live()) {
                Ok((backend, model, latency_ms)) => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "ok": true,
                            "backend": backend,
                            "model": model,
                            "latency_ms": latency_ms,
                        }))
                        .unwrap_or_default()
                    );
                }
                Err(e) => {
                    eprintln!("system1 probe failed: {e}");
                    std::process::exit(1);
                }
            }
        }
        Some("route") => {
            let query = args.iter().skip(2).cloned().collect::<Vec<_>>().join(" ");
            let report = rt.block_on(s1.route_detailed(&query));
            let pre = rt.block_on(s1.pre_route_tools(&query, Some(&report), true, 5));
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "slug": report.decision.slug,
                    "input": report.decision.input,
                    "confidence": report.decision.confidence,
                    "reason": report.decision.reason,
                    "escalate_to_llm": report.escalate_to_llm,
                    "complexity_pre_gate": report.complexity_pre_gate,
                    "laya": report.laya,
                    "pre_route": {
                        "router": pre.router,
                        "slugs": pre.slugs,
                        "reranked_by_s1": pre.reranked_by_s1,
                        "latency_ms": pre.latency_ms,
                    },
                }))
                .unwrap_or_default()
            );
        }
        Some("decide") => {
            system1_decide_cmd(args);
        }
        Some("status") | None => {
            let cache_ready = s1.cache_ready();
            let providers_file_status = match omni_utility_agent::load_providers_file(None) {
                Ok(Some(_)) => "loaded".to_owned(),
                Ok(None) => "absent".to_owned(),
                Err(e) => format!("error: {e}"),
            };
            let primary = omni_utility_agent::resolve_provider_chain(None, None, None, &[])
                .ok()
                .and_then(|c| c.into_iter().next());
            let fast_tier = omni_utility_agent::resolve_fast_provider(None, None, primary.as_ref())
                .ok()
                .flatten();
            let fast_timeout_secs = omni_utility_agent::resolve_fast_timeout_secs();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "provider": cfg.provider,
                    "model": cfg.model,
                    "base_url": cfg.base_url,
                    "threshold": cfg.threshold,
                    "batch_size": cfg.batch_size,
                    "cache": cfg.cache_path,
                    "cache_path": cfg.cache_path,
                    "cache_ready": cache_ready,
                    "enabled": cfg.enabled,
                    "auto_build": cfg.auto_build,
                    "providers_file": providers_file_status,
                    "fast_tier": {
                        "provider": fast_tier.as_ref().map(|f| f.kind.clone()),
                        "model": fast_tier.as_ref().map(|f| f.model.clone()),
                        "base_url": fast_tier.as_ref().map(|f| f.base_url.clone()),
                        "timeout_secs": fast_timeout_secs,
                    },
                    "embedding": {
                        "provider": cfg.provider,
                        "base_url": cfg.base_url,
                        "model": cfg.model,
                        "threshold": cfg.threshold,
                        "batch_size": cfg.batch_size,
                        "cache_path": cfg.cache_path,
                        "cache_ready": cache_ready,
                        "enabled": cfg.enabled,
                        "auto_build": cfg.auto_build,
                    },
                    "decision": {
                        "provider": cfg.decision.provider.canonical_name(),
                        "endpoint": cfg.decision.endpoint,
                        "model": cfg.decision.model,
                        "min_confidence": cfg.decision.min_confidence,
                        "max_len": cfg.decision.max_len,
                        "timeout_ms": cfg.decision.timeout_ms,
                        "allow_loopback": cfg.decision.allow_loopback,
                        "api_key_configured": cfg.decision.api_key.is_some(),
                    }
                }))
                .unwrap_or_default()
            );
        }
        Some(other) => {
            eprintln!("unknown system1 command: {other}");
            std::process::exit(2);
        }
    }
}

fn validate_provider_spec_if_explicit(spec: &str) -> Result<(), String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("--provider requires a non-empty value".to_owned());
    }
    let file = omni_utility_agent::load_providers_file(None)?;
    if let Some(ref f) = file {
        if f.providers.contains_key(trimmed) {
            return Ok(());
        }
    }
    if let Some((prefix, _)) = trimmed.split_once('/') {
        if let Some(ref f) = file {
            if f.providers.contains_key(prefix) {
                return Ok(());
            }
        }
        if omni_utility_agent::ProviderKind::parse(prefix).is_ok() {
            return Ok(());
        }
        return Err(format!("unknown provider prefix `{prefix}` in `{trimmed}`"));
    }
    omni_utility_agent::ProviderKind::parse(trimmed).map(|_| ())
}

fn ask(args: &[String]) {
    let mut words = Vec::new();
    let mut provider: Option<String> = None;
    let mut model: Option<String> = None;
    let mut base_url: Option<String> = None;
    let mut fast_provider_arg: Option<String> = None;
    let mut fast_model_arg: Option<String> = None;
    let mut fallbacks: Vec<String> = Vec::new();
    let mut laya_provider: Option<String> = None;
    let mut laya_url: Option<String> = None;
    let mut laya_model: Option<String> = None;
    let mut max_turns: usize = 8;
    let mut out_dir: Option<PathBuf> = None;
    let mut via_gap = false;
    let mut gap_conn = GapConnOpts::default();

    let mut i = 1;
    while i < args.len() {
        match parse_gap_conn_flag("ask", args, &mut i, &mut gap_conn) {
            Ok(true) => continue,
            Ok(false) => {}
            Err((code, msg)) => {
                eprintln!("{msg}");
                std::process::exit(code);
            }
        }
        let arg = &args[i];
        let mut take_val = |flag: &str| -> String {
            let Some(val) = args.get(i + 1) else {
                eprintln!("{flag} requires a value");
                std::process::exit(2);
            };
            i += 2;
            val.clone()
        };
        if arg == "--via-gap" {
            via_gap = true;
            i += 1;
        } else if let Some(val) = arg.strip_prefix("--provider=") {
            provider = Some(val.to_owned());
            i += 1;
        } else if arg == "--provider" {
            provider = Some(take_val("--provider"));
        } else if let Some(val) = arg.strip_prefix("--model=") {
            model = Some(val.to_owned());
            i += 1;
        } else if arg == "--model" {
            model = Some(take_val("--model"));
        } else if let Some(val) = arg.strip_prefix("--base-url=") {
            base_url = Some(val.to_owned());
            i += 1;
        } else if arg == "--base-url" {
            base_url = Some(take_val("--base-url"));
        } else if let Some(val) = arg.strip_prefix("--fast-provider=") {
            fast_provider_arg = Some(val.to_owned());
            i += 1;
        } else if arg == "--fast-provider" {
            fast_provider_arg = Some(take_val("--fast-provider"));
        } else if let Some(val) = arg.strip_prefix("--fast-model=") {
            fast_model_arg = Some(val.to_owned());
            i += 1;
        } else if arg == "--fast-model" {
            fast_model_arg = Some(take_val("--fast-model"));
        } else if let Some(val) = arg.strip_prefix("--fallback=") {
            for item in val.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                fallbacks.push(item.to_owned());
            }
            i += 1;
        } else if arg == "--fallback" {
            let raw = take_val("--fallback");
            for item in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                fallbacks.push(item.to_owned());
            }
        } else if let Some(val) = arg.strip_prefix("--laya-provider=") {
            laya_provider = Some(val.to_owned());
            i += 1;
        } else if arg == "--laya-provider" {
            laya_provider = Some(take_val("--laya-provider"));
        } else if let Some(val) = arg.strip_prefix("--laya-url=") {
            laya_url = Some(val.to_owned());
            i += 1;
        } else if arg == "--laya-url" {
            laya_url = Some(take_val("--laya-url"));
        } else if let Some(val) = arg.strip_prefix("--laya-model=") {
            laya_model = Some(val.to_owned());
            i += 1;
        } else if arg == "--laya-model" {
            laya_model = Some(take_val("--laya-model"));
        } else if let Some(val) = arg.strip_prefix("--max-turns=") {
            max_turns = match val.trim().parse::<usize>() {
                Ok(n) if n >= 1 => n.clamp(1, 16),
                _ => {
                    eprintln!("invalid --max-turns `{val}` (expected integer >= 1)");
                    std::process::exit(2);
                }
            };
            i += 1;
        } else if arg == "--max-turns" {
            let raw = take_val("--max-turns");
            max_turns = match raw.trim().parse::<usize>() {
                Ok(n) if n >= 1 => n.clamp(1, 16),
                _ => {
                    eprintln!("invalid --max-turns `{raw}` (expected integer >= 1)");
                    std::process::exit(2);
                }
            };
        } else if let Some(val) = arg.strip_prefix("--out=") {
            out_dir = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--out" {
            out_dir = Some(PathBuf::from(take_val("--out")));
        } else if arg.starts_with("--") {
            eprintln!("unknown option for ask: {arg}");
            std::process::exit(2);
        } else {
            words.push(arg.clone());
            i += 1;
        }
    }

    let question = words.join(" ");
    if question.is_empty() {
        eprintln!("ask needs a question");
        std::process::exit(2);
    }

    if let Some(ref p) = provider {
        if let Err(e) = validate_provider_spec_if_explicit(p) {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }

    let chain = match omni_utility_agent::resolve_provider_chain(
        provider.as_deref(),
        model.as_deref(),
        base_url.as_deref(),
        &fallbacks,
    ) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("provider resolution failed: {e}");
            std::process::exit(2);
        }
    };

    let fast_provider = match omni_utility_agent::resolve_fast_provider(
        fast_provider_arg.as_deref(),
        fast_model_arg.as_deref(),
        chain.first(),
    ) {
        Ok(fp) => fp,
        Err(e) => {
            eprintln!("fast provider resolution failed: {e}");
            std::process::exit(2);
        }
    };
    let fast_timeout =
        std::time::Duration::from_secs(omni_utility_agent::resolve_fast_timeout_secs());

    let mut s1_cfg = omni_utility_agent::System1Config::from_env();
    if let Err(e) = apply_laya_overrides(
        &mut s1_cfg.decision,
        laya_provider.as_deref(),
        laya_url.as_deref(),
        laya_model.as_deref(),
    ) {
        eprintln!("{e}");
        std::process::exit(2);
    }
    let system1 = omni_utility_agent::System1::new(s1_cfg);
    let rt = tokio::runtime::Runtime::new().expect("runtime");

    if via_gap {
        ask_via_gap(
            &question,
            &system1,
            &chain,
            fast_provider.as_ref(),
            fast_timeout,
            max_turns,
            &gap_conn,
            &rt,
        );
        return;
    }

    let agent = omni_utility_agent::EmbeddedAgent::new(omni_utility_agent::EmbeddedAgentConfig {
        providers: chain,
        fast_provider,
        fast_timeout,
        enable_pre_routed_discovery: true,
        max_tool_output_chars: omni_utility_agent::DEFAULT_MAX_TOOL_OUTPUT_CHARS,
        max_turns,
        system_prompt: None,
        allow_network_tools: true,
        execute_options: ExecuteOptions::local_cli(),
    });

    match rt.block_on(agent.run(&question, &system1)) {
        Ok(run_res) => {
            if let Some(ref dir) = out_dir {
                if let Err(e) = write_artifacts(dir, &run_res.artifacts) {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
            let artifacts_meta: Vec<serde_json::Value> = run_res
                .artifacts
                .iter()
                .map(|a| {
                    serde_json::json!({
                        "filename": a.filename,
                        "mime": a.mime,
                        "bytes": a.bytes.len()
                    })
                })
                .collect();
            let mut out_json = serde_json::json!({
                "mode": run_res.mode,
                "tier": run_res.tier,
                "pre_routed_slugs": run_res.pre_routed_slugs,
                "s1_reranked": run_res.s1_reranked,
                "latency_ms": run_res.latency_ms,
                "route": run_res.route,
                "answer": run_res.answer,
                "provider": run_res.provider,
                "model": run_res.model,
                "turns": run_res.turns,
                "tool_calls_executed": run_res.tool_calls_executed,
                "fallback_errors": run_res.fallback_errors,
                "warnings": run_res.warnings,
                "artifacts": artifacts_meta,
            });
            if let Some(tr) = run_res.tool_result {
                if let Some(obj) = out_json.as_object_mut() {
                    obj.insert("result".to_owned(), tr);
                }
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&out_json).unwrap_or_default()
            );
        }
        Err(e) => {
            eprintln!("agent error: {e}");
            std::process::exit(1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn ask_via_gap(
    question: &str,
    system1: &omni_utility_agent::System1,
    chain: &[omni_utility_agent::ProviderConfig],
    fast_provider: Option<&omni_utility_agent::ProviderConfig>,
    fast_timeout: std::time::Duration,
    max_turns: usize,
    gap_conn: &GapConnOpts,
    rt: &tokio::runtime::Runtime,
) {
    let started = std::time::Instant::now();
    let threshold = system1.config().threshold;
    let report = rt.block_on(system1.route_detailed(question));
    let decision = report.decision.clone();
    if decision.reason == "prompt injection suspected" {
        eprintln!("agent error: prompt injection suspected");
        std::process::exit(1);
    }

    if !report.escalate_to_llm && decision.confidence >= threshold {
        if let Some(slug) = decision
            .slug
            .as_ref()
            .filter(|s| omni_utility_agent::can_execute_direct_fast_path(s, &decision.input))
        {
            let field = slug.replace('-', "_");
            let req = if omni_utility_tools::is_network_slug(slug) {
                let inner_doc = format!(
                    "mutation {{ {field}(input: {}) {{ ok slug result warnings error {{ code message field hint }} }} }}",
                    omni_utility_agent::json_to_graphql_literal(&decision.input)
                );
                let mut vars = serde_json::Map::new();
                vars.insert("doc".to_owned(), serde_json::Value::String(inner_doc));
                GraphqlRequest {
                    query: Some(
                        "mutation($doc: String!) { gap { runPipeline(input: { steps: [{ id: \"net\", gapql: $doc }] }) { taskId state pendingApproval { id action summary sideEffect expiresAt } steps { id status data errors { code message } } } } }"
                            .to_owned(),
                    ),
                    operation_name: None,
                    variables: vars,
                    extensions: serde_json::Map::new(),
                }
            } else {
                let kw = if omni_utility_tools::is_nondeterministic_slug(slug) {
                    "mutation"
                } else {
                    "query"
                };
                let mut vars = serde_json::Map::new();
                vars.insert("input".to_owned(), decision.input.clone());
                GraphqlRequest {
                    query: Some(format!(
                        "{kw}($input: JSON) {{ {field}(input: $input) {{ ok slug result artifacts {{ filename mime bytes url sha256 }} warnings duration_ms error {{ code message field hint }} }} }}"
                    )),
                    operation_name: None,
                    variables: vars,
                    extensions: serde_json::Map::new(),
                }
            };

            match rt.block_on(execute_gap_single_async(&req, gap_conn)) {
                Ok(resp) => {
                    let resp_json = serde_json::to_value(&resp).unwrap_or_default();
                    let pending = extract_pending_approvals(&resp_json);
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "via": "gap",
                            "mode": "direct",
                            "tier": "direct",
                            "pre_routed_slugs": [],
                            "s1_reranked": false,
                            "latency_ms": started.elapsed().as_millis() as u64,
                            "route": decision,
                            "response": resp_json,
                            "pendingApprovals": pending,
                        }))
                        .unwrap_or_default()
                    );
                    if !resp.errors.is_empty() && pending.is_empty() {
                        std::process::exit(1);
                    }
                    return;
                }
                Err((code, msg)) => {
                    eprintln!("GAP execution error: {msg}");
                    std::process::exit(code);
                }
            }
        }
    }

    let pre = rt.block_on(system1.pre_route_tools(question, Some(&report), true, 5));
    let prefer_fast_tier =
        omni_utility_agent::should_route_to_fast_llm(question, &report, fast_provider.is_some());
    let loop_opts = omni_utility_agent::LlmLoopOptions {
        pre_routed_block: (!pre.prompt_block.trim().is_empty()).then_some(pre.prompt_block),
        fast_provider: fast_provider.cloned(),
        fast_timeout,
        prefer_fast_tier,
        max_tool_output_chars: omni_utility_agent::DEFAULT_MAX_TOOL_OUTPUT_CHARS,
    };
    let system_prompt = "You are the Omni Utility assistant running through the GAP gateway (allow_fs=false). Use only the 5 `omni_utility_*` meta-tools. When `[OMNI_RELEVANT_TOOLS]` lists a matching tool and its parameters, call it directly on Turn 1.";
    let all_pending = Arc::new(std::sync::Mutex::new(Vec::new()));
    let res = rt.block_on(omni_utility_agent::run_llm_with_meta_executor_with_options(
        chain,
        system_prompt,
        question,
        max_turns,
        &loop_opts,
        |name, args| {
            let pending_sink = Arc::clone(&all_pending);
            async move {
                if !omni_utility_gap::META_OPS.contains(&name.as_str()) {
                    return serde_json::json!({
                        "error": format!("invalid meta-tool: {name}")
                    });
                }
                let mut vars = serde_json::Map::new();
                vars.insert("input".to_owned(), args);
                let req = GraphqlRequest {
                    query: Some(format!(
                        "query($input: JSON) {{ {name}(input: $input) {{ ok slug result artifacts {{ filename mime bytes url sha256 }} warnings duration_ms error {{ code message field hint }} }} }}"
                    )),
                    operation_name: None,
                    variables: vars,
                    extensions: serde_json::Map::new(),
                };
                match execute_gap_single_async(&req, gap_conn).await {
                    Ok(resp) => {
                        let v = serde_json::to_value(&resp).unwrap_or_default();
                        let found = extract_pending_approvals(&v);
                        if !found.is_empty() {
                            if let Ok(mut guard) = pending_sink.lock() {
                                guard.extend(found);
                            }
                        }
                        v
                    }
                    Err((_, msg)) => serde_json::json!({ "error": msg }),
                }
            }
        },
    ));

    match res {
        Ok(loop_res) => {
            let pending = all_pending.lock().map(|g| g.clone()).unwrap_or_default();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "via": "gap",
                    "mode": "llm",
                    "tier": loop_res.tier,
                    "pre_routed_slugs": pre.slugs,
                    "s1_reranked": pre.reranked_by_s1,
                    "latency_ms": started.elapsed().as_millis() as u64,
                    "answer": loop_res.answer,
                    "route": decision,
                    "provider": loop_res.provider,
                    "model": loop_res.model,
                    "turns": loop_res.turns,
                    "tool_calls_executed": loop_res.tool_calls_executed,
                    "fallback_errors": loop_res.fallback_errors,
                    "pendingApprovals": pending,
                }))
                .unwrap_or_default()
            );
        }
        Err(e) => {
            eprintln!("agent error: {e}");
            std::process::exit(1);
        }
    }
}

fn approvals_cmd(args: &[String]) {
    let Some(sub) = args.get(1).map(String::as_str) else {
        eprintln!("usage: omni-utility approvals <list|decide> ...");
        std::process::exit(2);
    };
    let mut conn = GapConnOpts::default();
    match sub {
        "list" => {
            let mut i = 2;
            while i < args.len() {
                match parse_gap_conn_flag("approvals list", args, &mut i, &mut conn) {
                    Ok(true) => continue,
                    Ok(false) => {
                        eprintln!("unknown option for approvals list: {}", args[i]);
                        std::process::exit(2);
                    }
                    Err((code, msg)) => {
                        eprintln!("{msg}");
                        std::process::exit(code);
                    }
                }
            }
            let req = GraphqlRequest {
                query: Some(PENDING_APPROVALS_QUERY.to_owned()),
                operation_name: None,
                variables: serde_json::Map::new(),
                extensions: serde_json::Map::new(),
            };
            match execute_gap_single(&req, &conn) {
                Ok(resp) => {
                    let resp_json = serde_json::to_value(&resp).unwrap_or_default();
                    let items = extract_pending_approvals(&resp_json);
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "count": items.len(),
                            "pendingApprovals": items,
                        }))
                        .unwrap_or_default()
                    );
                    if !resp.errors.is_empty() {
                        std::process::exit(1);
                    }
                }
                Err((code, msg)) => {
                    eprintln!("{msg}");
                    std::process::exit(code);
                }
            }
        }
        "decide" => {
            let mut task_id: Option<String> = None;
            let mut approval_id: Option<String> = None;
            let mut decision_raw: Option<String> = None;
            let mut note: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match parse_gap_conn_flag("approvals decide", args, &mut i, &mut conn) {
                    Ok(true) => continue,
                    Ok(false) => {}
                    Err((code, msg)) => {
                        eprintln!("{msg}");
                        std::process::exit(code);
                    }
                }
                let arg = &args[i];
                if let Some(v) = arg.strip_prefix("--task=") {
                    task_id = Some(v.to_owned());
                    i += 1;
                } else if arg == "--task" {
                    let Some(v) = args.get(i + 1) else {
                        eprintln!("--task requires a task ID");
                        std::process::exit(2);
                    };
                    task_id = Some(v.clone());
                    i += 2;
                } else if let Some(v) = arg.strip_prefix("--approval=") {
                    approval_id = Some(v.to_owned());
                    i += 1;
                } else if arg == "--approval" {
                    let Some(v) = args.get(i + 1) else {
                        eprintln!("--approval requires an approval ID");
                        std::process::exit(2);
                    };
                    approval_id = Some(v.clone());
                    i += 2;
                } else if let Some(v) = arg.strip_prefix("--decision=") {
                    decision_raw = Some(v.to_owned());
                    i += 1;
                } else if arg == "--decision" {
                    let Some(v) = args.get(i + 1) else {
                        eprintln!("--decision requires APPROVE or DENY");
                        std::process::exit(2);
                    };
                    decision_raw = Some(v.clone());
                    i += 2;
                } else if let Some(v) = arg.strip_prefix("--note=") {
                    note = Some(v.to_owned());
                    i += 1;
                } else if arg == "--note" {
                    let Some(v) = args.get(i + 1) else {
                        eprintln!("--note requires text");
                        std::process::exit(2);
                    };
                    note = Some(v.clone());
                    i += 2;
                } else {
                    eprintln!("unknown option for approvals decide: {arg}");
                    std::process::exit(2);
                }
            }
            let (Some(tid), Some(aid), Some(dec_s)) = (task_id, approval_id, decision_raw) else {
                eprintln!("usage: omni-utility approvals decide --task ID --approval ID --decision APPROVE|DENY [--note TEXT] [--socket PATH] [--framing auto|json|binary] [--config PATH] [--no-daemon]");
                std::process::exit(2);
            };
            let approve = match dec_s.trim().to_ascii_uppercase().as_str() {
                "APPROVE" | "YES" | "TRUE" => true,
                "DENY" | "REJECT" | "NO" | "FALSE" => false,
                other => {
                    eprintln!("invalid --decision `{other}` (expected APPROVE or DENY)");
                    std::process::exit(2);
                }
            };
            let (query, vars_val) = decide_approval_mutation(&tid, &aid, approve, note.as_deref());
            let variables = vars_val.as_object().cloned().unwrap_or_default();
            let req = GraphqlRequest {
                query: Some(query),
                operation_name: None,
                variables,
                extensions: serde_json::Map::new(),
            };
            match execute_gap_single(&req, &conn) {
                Ok(resp) => {
                    let resp_json = serde_json::to_value(&resp).unwrap_or_default();
                    let next_pending = extract_pending_approvals(&resp_json);
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "response": resp_json,
                            "nextPendingApprovals": next_pending,
                        }))
                        .unwrap_or_default()
                    );
                    if !resp.errors.is_empty() {
                        std::process::exit(1);
                    }
                }
                Err((code, msg)) => {
                    eprintln!("{msg}");
                    std::process::exit(code);
                }
            }
        }
        other => {
            eprintln!("unknown approvals command: {other} (expected list or decide)");
            std::process::exit(2);
        }
    }
}

fn run(args: &[String]) {
    let Some(slug) = args.get(1) else {
        eprintln!("run needs a slug");
        std::process::exit(2);
    };
    let input_flag = match parse_flag_value(args, "--input") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let in_file = match parse_flag_value(args, "--in") {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let out_dir = match parse_flag_value(args, "--out") {
        Ok(v) => v.map_or_else(|| PathBuf::from("."), PathBuf::from),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };

    let mut input = "{}".to_owned();
    if let Some(raw) = input_flag {
        input = raw;
    } else if let Some(p) = in_file {
        input = std::fs::read_to_string(&p).unwrap_or_else(|e| {
            eprintln!("cannot read {p}: {e}");
            std::process::exit(2);
        });
    } else if args.iter().any(|a| a == "--stdin") {
        let mut s = String::new();
        if let Err(e) = std::io::stdin().read_to_string(&mut s) {
            eprintln!("cannot read stdin: {e}");
            std::process::exit(1);
        }
        input = s;
    }

    let value: serde_json::Value = match serde_json::from_str(&input) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("invalid JSON: {e}");
            std::process::exit(2);
        }
    };
    let opts = ExecuteOptions::local_cli();
    match omni_utility_tools::execute(slug, &value, &opts) {
        Ok(out) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&out.result).unwrap_or_default()
            );
            if let Err(e) = write_artifacts(&out_dir, &out.artifacts) {
                eprintln!("{e}");
                std::process::exit(1);
            }
            for w in out.warnings {
                eprintln!("warning: {w}");
            }
        }
        Err(e) => {
            eprintln!("{}", serde_json::to_string_pretty(&e).unwrap_or_default());
            std::process::exit(1);
        }
    }
}

fn default_gateway_state_base_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join(".omnienc").join("gateway");
        }
    }
    std::env::temp_dir().join(format!("omni-utility-gateway-{}", std::process::id()))
}

fn resolve_blob_dir(sf: &ServerFile) -> PathBuf {
    let raw = Path::new(&sf.config().storage.blob_dir);
    if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        sf.base_dir().join(raw)
    }
}

fn load_server_file_or_dev_default(
    explicit_config: Option<&Path>,
) -> Result<(ServerFile, Arc<OmniUtilityArtifactStore>), (i32, String)> {
    let sf = if let Some(path) = explicit_config {
        ServerFile::load(path)
            .map_err(|e| (2, format!("cannot load config `{}`: {e}", path.display())))?
    } else {
        let repo_cfg = Path::new("configs/gap.toml");
        if repo_cfg.is_file() {
            ServerFile::load(repo_cfg).map_err(|e| {
                (
                    2,
                    format!("cannot load config `{}`: {e}", repo_cfg.display()),
                )
            })?
        } else {
            let base_dir = default_gateway_state_base_dir();
            std::fs::create_dir_all(&base_dir).map_err(|e| {
                (
                    1,
                    format!("cannot create state dir `{}`: {e}", base_dir.display()),
                )
            })?;
            let mut cfg = GapConfig {
                profile: Profile::Dev,
                ..GapConfig::default()
            };
            cfg.auth.allow_anonymous = true;
            cfg.gateway.default_tenant =
                TenantId::new("omni-utility").unwrap_or_else(|_| TenantId::default_tenant());
            cfg.limits.max_request_body_bytes = 16 * 1024 * 1024;
            cfg.limits.max_response_body_bytes = 64 * 1024 * 1024;
            cfg.limits.max_pipeline_steps = 16;
            cfg.telemetry.log_json = false;
            ServerFile::from_config_in_dir(cfg, base_dir)
                .map_err(|e| (2, format!("invalid default dev GapConfig: {e}")))?
        }
    };

    let blob_dir = resolve_blob_dir(&sf);
    let store = OmniUtilityArtifactStore::new(&blob_dir).map_err(|e| {
        (
            1,
            format!(
                "cannot initialize artifact store `{}`: {e}",
                blob_dir.display()
            ),
        )
    })?;
    Ok((sf, Arc::new(store)))
}

fn strip_unix_prefix(raw: &str) -> PathBuf {
    PathBuf::from(raw.strip_prefix("unix://").unwrap_or(raw))
}

fn pid_file_for_socket(socket_path: &Path) -> PathBuf {
    socket_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .join("hub.pid")
}

fn ensure_private_socket_dir(socket_path: &Path) -> Result<(), String> {
    if let Some(parent) = socket_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create socket directory `{}`: {e}", parent.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700)).map_err(
                |e| format!("cannot set 0700 permissions on `{}`: {e}", parent.display()),
            )?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MultiExecMode {
    Batch,
    Pipelined,
}

#[derive(Debug, Default)]
struct GapConnOpts {
    socket: Option<PathBuf>,
    config: Option<PathBuf>,
    framing: FramingMode,
    no_daemon: bool,
}

fn parse_gap_conn_flag(
    cmd: &str,
    args: &[String],
    i: &mut usize,
    opts: &mut GapConnOpts,
) -> Result<bool, (i32, String)> {
    let arg = &args[*i];
    if let Some(val) = arg.strip_prefix("--socket=") {
        opts.socket = Some(strip_unix_prefix(val));
        *i += 1;
        Ok(true)
    } else if arg == "--socket" {
        let Some(val) = args.get(*i + 1) else {
            return Err((2, "--socket requires a path".to_owned()));
        };
        opts.socket = Some(strip_unix_prefix(val));
        *i += 2;
        Ok(true)
    } else if let Some(val) = arg.strip_prefix("--framing=") {
        opts.framing = FramingMode::parse(val).map_err(|m| (2, m))?;
        *i += 1;
        Ok(true)
    } else if arg == "--framing" {
        let Some(val) = args.get(*i + 1) else {
            return Err((
                2,
                "--framing requires one of: auto, json, binary".to_owned(),
            ));
        };
        opts.framing = FramingMode::parse(val).map_err(|m| (2, m))?;
        *i += 2;
        Ok(true)
    } else if let Some(val) = arg.strip_prefix("--config=") {
        opts.config = Some(PathBuf::from(val));
        *i += 1;
        Ok(true)
    } else if arg == "--config" {
        let Some(val) = args.get(*i + 1) else {
            return Err((2, format!("--config for {cmd} requires a path")));
        };
        opts.config = Some(PathBuf::from(val));
        *i += 2;
        Ok(true)
    } else if arg == "--no-daemon" {
        opts.no_daemon = true;
        *i += 1;
        Ok(true)
    } else {
        Ok(false)
    }
}

fn build_cli_request_context(gw: &gap_server::EmbeddedGateway) -> Result<RequestContext, String> {
    let cfg = &gw.assembled().config;
    let tenant = cfg.gateway.default_tenant.clone();
    let mut principal = Principal::new(
        "omni-utility-cli-local",
        PrincipalKind::Human,
        tenant.clone(),
    );
    let mut scopes = BTreeSet::new();
    scopes.insert("read".to_owned());
    scopes.insert("read:all".to_owned());
    scopes.insert("mutate:run".to_owned());
    scopes.insert("write".to_owned());
    scopes.insert("tasks:decide".to_owned());
    scopes.insert("cua:read".to_owned());
    principal.scopes = scopes;
    principal = principal.with_transport_origin(TransportOrigin::InProcess, None, None);

    let deadline = Instant::now() + Duration::from_millis(cfg.limits.request_deadline_ms.max(1));
    let snapshot = gw.assembled().snapshot_handle.pin();
    RequestContext::try_new(
        Uuid::now_v7(),
        tenant,
        principal,
        deadline,
        Budget::new(cfg.limits.max_cost_units),
        TraceCtx::generate_root(true),
        0,
        None,
        snapshot,
    )
    .map_err(|e| format!("failed to build request context: {}", e.message()))
}

async fn execute_gap_single_async(
    req: &GraphqlRequest,
    opts: &GapConnOpts,
) -> Result<gap_core::traits::GraphqlResponse, (i32, String)> {
    let socket_path = opts.socket.clone().unwrap_or_else(default_local_ipc_socket);

    #[cfg(unix)]
    if !opts.no_daemon && socket_path.exists() {
        let ipc_attempt: Result<_, std::io::Error> = async {
            let mut client = LocalIpcClient::connect_unix(&socket_path).await?;
            let res = match opts.framing {
                FramingMode::Binary => client.execute_binary(req).await,
                FramingMode::Auto | FramingMode::Json => client.execute(req).await,
            };
            Ok(res)
        }
        .await;
        if let Ok(exec_res) = ipc_attempt {
            return exec_res.map_err(|e| (1, format!("local IPC execution failed: {e}")));
        }
    }
    #[cfg(not(unix))]
    let _ = &socket_path;

    let (sf, store) = load_server_file_or_dev_default(opts.config.as_deref())?;
    let query = req.query.clone().unwrap_or_default();
    let op_name = req.operation_name.as_deref();
    let vars = serde_json::Value::Object(req.variables.clone());
    let gw = build_omni_utility_gateway(sf, store)
        .await
        .map_err(|e| (1, format!("failed to build gateway: {e}")))?;
    let ctx = build_cli_request_context(&gw).map_err(|e| (1, e))?;
    Ok(gw.execute(ctx, &query, vars, op_name).await)
}

fn execute_gap_single(
    req: &GraphqlRequest,
    opts: &GapConnOpts,
) -> Result<gap_core::traits::GraphqlResponse, (i32, String)> {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(execute_gap_single_async(req, opts))
}

fn execute_gap_many(
    requests: Vec<GraphqlRequest>,
    mode: MultiExecMode,
    opts: &GapConnOpts,
) -> Result<Vec<gap_core::traits::GraphqlResponse>, (i32, String)> {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let socket_path = opts.socket.clone().unwrap_or_else(default_local_ipc_socket);

    #[cfg(unix)]
    if !opts.no_daemon && socket_path.exists() {
        let ipc_attempt = rt.block_on(async {
            let mut client = LocalIpcClient::connect_unix(&socket_path).await?;
            let items: Vec<(GraphqlRequest, _)> =
                requests.iter().cloned().map(|r| (r, Vec::new())).collect();
            let res = match mode {
                MultiExecMode::Batch => client.execute_binary_batch(items).await,
                MultiExecMode::Pipelined => client.execute_binary_pipelined(items).await,
            };
            Ok::<_, std::io::Error>(res)
        });
        if let Ok(exec_res) = ipc_attempt {
            return exec_res
                .map_err(|e| (1, format!("local IPC GAPB batch/pipelined failed: {e}")));
        }
    }
    #[cfg(not(unix))]
    let _ = (&socket_path, mode);

    let (sf, store) = load_server_file_or_dev_default(opts.config.as_deref())?;
    rt.block_on(async {
        let gw = build_omni_utility_gateway(sf, store)
            .await
            .map_err(|e| (1, format!("failed to build gateway: {e}")))?;
        let mut out = Vec::with_capacity(requests.len());
        for req in requests {
            let ctx = build_cli_request_context(&gw).map_err(|e| (1, e))?;
            let query = req.query.unwrap_or_default();
            let vars = serde_json::Value::Object(req.variables);
            out.push(
                gw.execute(ctx, &query, vars, req.operation_name.as_deref())
                    .await,
            );
        }
        Ok(out)
    })
}

fn load_inline_or_file_json(raw: &str, label: &str) -> Result<serde_json::Value, String> {
    let text = if let Some(path) = raw.strip_prefix('@') {
        std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read {label} file `{path}`: {e}"))?
    } else {
        raw.to_owned()
    };
    serde_json::from_str(&text).map_err(|e| format!("invalid {label} JSON: {e}"))
}

fn parse_exec_batch_file(path: &Path) -> Result<Vec<GraphqlRequest>, (i32, String)> {
    let raw = std::fs::read_to_string(path).map_err(|e| {
        (
            2,
            format!("failed to read batch file `{}`: {e}", path.display()),
        )
    })?;
    let val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| (2, format!("invalid JSON in `{}`: {e}", path.display())))?;
    let Some(items) = val.as_array() else {
        return Err((
            2,
            format!("batch file `{}` must contain a JSON array", path.display()),
        ));
    };
    if items.is_empty() {
        return Err((2, "batch file must contain at least 1 query".to_owned()));
    }
    if items.len() > MAX_BATCH_SIZE {
        return Err((
            2,
            format!(
                "batch file has {} entries (max {MAX_BATCH_SIZE})",
                items.len()
            ),
        ));
    }
    let mut requests = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        match item {
            serde_json::Value::String(q) if !q.trim().is_empty() => requests.push(GraphqlRequest {
                query: Some(q.clone()),
                operation_name: None,
                variables: serde_json::Map::new(),
                extensions: serde_json::Map::new(),
            }),
            serde_json::Value::Object(obj) => {
                let Some(q) = obj
                    .get("query")
                    .and_then(serde_json::Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                else {
                    return Err((
                        2,
                        format!("batch item [{idx}] missing non-empty string field `query`"),
                    ));
                };
                let variables = match obj.get("variables") {
                    None | Some(serde_json::Value::Null) => serde_json::Map::new(),
                    Some(serde_json::Value::Object(m)) => m.clone(),
                    Some(_) => {
                        return Err((
                            2,
                            format!(
                                "batch item [{idx}] field `variables` must be an object or null"
                            ),
                        ));
                    }
                };
                let operation_name = obj
                    .get("operationName")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                requests.push(GraphqlRequest {
                    query: Some(q.to_owned()),
                    operation_name,
                    variables,
                    extensions: serde_json::Map::new(),
                });
            }
            _ => {
                return Err((
                    2,
                    format!("batch item [{idx}] must be a non-empty query string or object"),
                ));
            }
        }
    }
    Ok(requests)
}

fn exec_gapql(args: &[String]) {
    let mut query: Option<String> = None;
    let mut vars_raw = "{}".to_owned();
    let mut batch_file: Option<PathBuf> = None;
    let mut pipelined_file: Option<PathBuf> = None;
    let mut conn = GapConnOpts::default();

    let mut i = 1;
    while i < args.len() {
        match parse_gap_conn_flag("exec", args, &mut i, &mut conn) {
            Ok(true) => continue,
            Ok(false) => {}
            Err((code, msg)) => {
                eprintln!("{msg}");
                std::process::exit(code);
            }
        }
        let arg = &args[i];
        if let Some(val) = arg
            .strip_prefix("--vars=")
            .or_else(|| arg.strip_prefix("--variables="))
        {
            vars_raw = val.to_owned();
            i += 1;
        } else if arg == "--vars" || arg == "--variables" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("{arg} requires a JSON value");
                std::process::exit(2);
            };
            vars_raw = val.clone();
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--batch=") {
            batch_file = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--batch" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("--batch requires a JSON file path");
                std::process::exit(2);
            };
            batch_file = Some(PathBuf::from(val));
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--pipelined=") {
            pipelined_file = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--pipelined" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("--pipelined requires a JSON file path");
                std::process::exit(2);
            };
            pipelined_file = Some(PathBuf::from(val));
            i += 2;
        } else if arg.starts_with("--") {
            eprintln!("unknown option for exec: {arg}");
            std::process::exit(2);
        } else if query.is_none() {
            query = Some(arg.clone());
            i += 1;
        } else {
            eprintln!("unexpected extra positional argument for exec: {arg}");
            std::process::exit(2);
        }
    }

    if batch_file.is_some() && pipelined_file.is_some() {
        eprintln!("cannot combine --batch and --pipelined");
        std::process::exit(2);
    }
    if (batch_file.is_some() || pipelined_file.is_some()) && query.is_some() {
        eprintln!("cannot combine positional <gapql> query with --batch or --pipelined");
        std::process::exit(2);
    }

    if let Some((path, mode)) = batch_file
        .map(|p| (p, MultiExecMode::Batch))
        .or_else(|| pipelined_file.map(|p| (p, MultiExecMode::Pipelined)))
    {
        let requests = match parse_exec_batch_file(&path) {
            Ok(reqs) => reqs,
            Err((code, msg)) => {
                eprintln!("{msg}");
                std::process::exit(code);
            }
        };
        match execute_gap_many(requests, mode, &conn) {
            Ok(resps) => {
                let has_errors = resps.iter().any(|r| !r.errors.is_empty());
                println!(
                    "{}",
                    serde_json::to_string_pretty(&resps).unwrap_or_default()
                );
                if has_errors {
                    std::process::exit(1);
                }
            }
            Err((code, msg)) => {
                eprintln!("{msg}");
                std::process::exit(code);
            }
        }
        return;
    }

    let Some(query) = query.filter(|q| !q.trim().is_empty()) else {
        eprintln!("exec requires a non-empty GraphQL/GAP-QL query string (or --batch/--pipelined)");
        std::process::exit(2);
    };

    let parsed_vars: serde_json::Value = match serde_json::from_str(&vars_raw) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("invalid --vars JSON: {e}");
            std::process::exit(2);
        }
    };
    let var_map = match parsed_vars {
        serde_json::Value::Object(m) => m,
        serde_json::Value::Null => serde_json::Map::new(),
        _ => {
            eprintln!("--vars must be a JSON object or null");
            std::process::exit(2);
        }
    };

    let req = GraphqlRequest {
        query: Some(query),
        operation_name: None,
        variables: var_map,
        extensions: serde_json::Map::new(),
    };
    match execute_gap_single(&req, &conn) {
        Ok(r) => {
            println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            if !r.errors.is_empty() {
                std::process::exit(1);
            }
        }
        Err((code, msg)) => {
            eprintln!("{msg}");
            std::process::exit(code);
        }
    }
}

fn doctor_cmd(args: &[String]) {
    let mut config_path = PathBuf::from("configs/gap.toml");
    let mut as_json = false;
    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--json" {
            as_json = true;
            i += 1;
        } else if let Some(val) = arg.strip_prefix("--config=") {
            config_path = PathBuf::from(val);
            i += 1;
        } else if arg == "--config" || arg == "-c" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("{arg} requires a path");
                std::process::exit(2);
            };
            config_path = PathBuf::from(val);
            i += 2;
        } else {
            eprintln!("unknown option for doctor: {arg}");
            std::process::exit(2);
        }
    }

    let report = run_doctor(&config_path);
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else {
        println!(
            "omni-utility doctor (GAP v{}) — {}",
            report.gap_version, report.config_path
        );
        for check in &report.checks {
            let tag = match check.status {
                CheckStatus::Pass => "PASS",
                CheckStatus::Warn => "WARN",
                CheckStatus::Fail => "FAIL",
            };
            println!("  [{tag}] {}: {}", check.id, check.detail);
            if let Some(rem) = &check.remediation {
                println!("         hint: {rem}");
            }
        }
        println!(
            "summary: {} passed, {} warnings, {} failed (ok={})",
            report.passed, report.warnings, report.failed, report.ok
        );
    }
    if !report.ok {
        std::process::exit(1);
    }
}

fn search_cmd(args: &[String]) {
    let mut query: Option<String> = None;
    let mut first: i64 = 10;
    let mut conn = GapConnOpts::default();
    let mut i = 1;
    while i < args.len() {
        match parse_gap_conn_flag("search", args, &mut i, &mut conn) {
            Ok(true) => continue,
            Ok(false) => {}
            Err((code, msg)) => {
                eprintln!("{msg}");
                std::process::exit(code);
            }
        }
        let arg = &args[i];
        if let Some(val) = arg.strip_prefix("--first=") {
            first = match val.parse::<i64>() {
                Ok(n) => n.clamp(1, 50),
                Err(_) => {
                    eprintln!("invalid --first integer: `{val}`");
                    std::process::exit(2);
                }
            };
            i += 1;
        } else if arg == "--first" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("--first requires an integer");
                std::process::exit(2);
            };
            first = match val.parse::<i64>() {
                Ok(n) => n.clamp(1, 50),
                Err(_) => {
                    eprintln!("invalid --first integer: `{val}`");
                    std::process::exit(2);
                }
            };
            i += 2;
        } else if arg.starts_with("--") {
            eprintln!("unknown option for search: {arg}");
            std::process::exit(2);
        } else if query.is_none() {
            query = Some(arg.clone());
            i += 1;
        } else {
            eprintln!("unexpected extra positional argument for search: {arg}");
            std::process::exit(2);
        }
    }

    let Some(q) = query.filter(|s| !s.trim().is_empty()) else {
        eprintln!("usage: omni-utility search <query> [--first N] [--socket PATH] [--framing auto|json|binary] [--config PATH] [--no-daemon]");
        std::process::exit(2);
    };

    let mut variables = serde_json::Map::new();
    variables.insert("q".to_owned(), serde_json::Value::String(q));
    variables.insert("first".to_owned(), serde_json::Value::Number(first.into()));
    let req = GraphqlRequest {
        query: Some(
            "query($q: String!, $first: Int!) { __search(query: $q, first: $first) { abstained hits { name score } } }"
                .to_owned(),
        ),
        operation_name: None,
        variables,
        extensions: serde_json::Map::new(),
    };
    match execute_gap_single(&req, &conn) {
        Ok(r) => {
            println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            if !r.errors.is_empty() {
                std::process::exit(1);
            }
        }
        Err((code, msg)) => {
            eprintln!("{msg}");
            std::process::exit(code);
        }
    }
}

fn decide_cmd(args: &[String]) {
    let mut state_raw: Option<String> = None;
    let mut questions_raw: Option<String> = None;
    let mut conn = GapConnOpts::default();
    let mut i = 1;
    while i < args.len() {
        match parse_gap_conn_flag("decide", args, &mut i, &mut conn) {
            Ok(true) => continue,
            Ok(false) => {}
            Err((code, msg)) => {
                eprintln!("{msg}");
                std::process::exit(code);
            }
        }
        let arg = &args[i];
        if let Some(val) = arg.strip_prefix("--state=") {
            state_raw = Some(val.to_owned());
            i += 1;
        } else if arg == "--state" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("--state requires JSON or @FILE");
                std::process::exit(2);
            };
            state_raw = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--questions=") {
            questions_raw = Some(val.to_owned());
            i += 1;
        } else if arg == "--questions" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("--questions requires JSON array or @FILE");
                std::process::exit(2);
            };
            questions_raw = Some(val.clone());
            i += 2;
        } else {
            eprintln!("unknown option for decide: {arg}");
            std::process::exit(2);
        }
    }

    let (Some(state_raw), Some(questions_raw)) = (state_raw, questions_raw) else {
        eprintln!("usage: omni-utility decide --state <JSON|@FILE> --questions <JSON|@FILE> [--socket PATH] [--framing auto|json|binary] [--config PATH] [--no-daemon]");
        std::process::exit(2);
    };

    let state = match load_inline_or_file_json(&state_raw, "--state") {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };
    let questions = match load_inline_or_file_json(&questions_raw, "--questions") {
        Ok(v) if v.is_array() => v,
        Ok(_) => {
            eprintln!("--questions must be a JSON array");
            std::process::exit(2);
        }
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };

    let mut variables = serde_json::Map::new();
    variables.insert("state".to_owned(), state);
    variables.insert("questions".to_owned(), questions);
    let req = GraphqlRequest {
        query: Some(
            "query($state: JSON!, $questions: [DecisionQuestionInput!]!) { gap { decide(input: { state: $state, questions: $questions }) { status outputTokens answers { key kind yes choice score noul confidence probabilities { key probability } } } } }"
                .to_owned(),
        ),
        operation_name: None,
        variables,
        extensions: serde_json::Map::new(),
    };
    match execute_gap_single(&req, &conn) {
        Ok(r) => {
            println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            if !r.errors.is_empty() {
                std::process::exit(1);
            }
        }
        Err((code, msg)) => {
            eprintln!("{msg}");
            std::process::exit(code);
        }
    }
}

fn schema_cmd(args: &[String]) {
    let mut branch_filter: Option<String> = None;
    let mut conn = GapConnOpts::default();
    let mut i = 1;
    while i < args.len() {
        match parse_gap_conn_flag("schema", args, &mut i, &mut conn) {
            Ok(true) => continue,
            Ok(false) => {}
            Err((code, msg)) => {
                eprintln!("{msg}");
                std::process::exit(code);
            }
        }
        let arg = &args[i];
        if let Some(val) = arg.strip_prefix("--branch=") {
            branch_filter = Some(val.to_owned());
            i += 1;
        } else if arg == "--branch" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("--branch requires a branch ID");
                std::process::exit(2);
            };
            branch_filter = Some(val.clone());
            i += 2;
        } else {
            eprintln!("unknown option for schema: {arg}");
            std::process::exit(2);
        }
    }

    let req = GraphqlRequest {
        query: Some(
            "{ __metaGraph { generation groupCount tokensEstimate branches { id protocol trust status synopsis nodeCategories edgePredicates operationCount readOnlyCount mutatingCount } } }"
                .to_owned(),
        ),
        operation_name: None,
        variables: serde_json::Map::new(),
        extensions: serde_json::Map::new(),
    };
    match execute_gap_single(&req, &conn) {
        Ok(r) => {
            if !r.errors.is_empty() {
                println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
                std::process::exit(1);
            }
            if let Some(target_id) = branch_filter {
                let branch = r
                    .data
                    .as_ref()
                    .and_then(|d| d.pointer("/__metaGraph/branches"))
                    .and_then(serde_json::Value::as_array)
                    .and_then(|arr| {
                        arr.iter().find(|b| {
                            b.get("id").and_then(serde_json::Value::as_str)
                                == Some(target_id.as_str())
                        })
                    });
                let Some(found) = branch else {
                    eprintln!("branch not found: `{target_id}`");
                    std::process::exit(1);
                };
                println!(
                    "{}",
                    serde_json::to_string_pretty(found).unwrap_or_default()
                );
            } else {
                println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            }
        }
        Err((code, msg)) => {
            eprintln!("{msg}");
            std::process::exit(code);
        }
    }
}

fn mcp_cmd(args: &[String]) {
    let mut stdio = false;
    let mut config_opt: Option<PathBuf> = None;

    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--stdio" {
            stdio = true;
            i += 1;
        } else if let Some(val) = arg.strip_prefix("--config=") {
            config_opt = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--config" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("--config requires a path");
                std::process::exit(2);
            };
            config_opt = Some(PathBuf::from(val));
            i += 2;
        } else {
            eprintln!("unknown option for mcp: {arg}");
            std::process::exit(2);
        }
    }

    if !stdio {
        eprintln!("usage: omni-utility mcp --stdio [--config PATH]");
        std::process::exit(2);
    }

    let (sf, store) = match load_server_file_or_dev_default(config_opt.as_deref()) {
        Ok(pair) => pair,
        Err((code, msg)) => {
            eprintln!("{msg}");
            std::process::exit(code);
        }
    };
    init_tracing_with_redactor(&sf.config().telemetry, Arc::clone(sf.secret_redactor()));

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let res = rt.block_on(async {
        let gw = build_omni_utility_gateway(sf, store)
            .await
            .map_err(|e| format!("failed to build gateway: {e}"))?;
        serve_stdio(gw.assembled())
            .await
            .map_err(|e| format!("stdio MCP error: {e}"))
    });
    if let Err(msg) = res {
        eprintln!("{msg}");
        std::process::exit(1);
    }
}

fn ngc_cmd(args: &[String]) {
    let mut stdio = false;
    let mut uds: Option<PathBuf> = None;
    let mut module_opt: Option<String> = None;
    let mut blob_dir_opt: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => {
                print_usage();
                return;
            }
            "--stdio" => {
                stdio = true;
                i += 1;
            }
            "--uds" => {
                let next_is_val = args.get(i + 1).is_some_and(|next| !next.starts_with('-'));
                if next_is_val {
                    uds = Some(strip_unix_prefix(&args[i + 1]));
                    i += 2;
                } else {
                    uds = Some(default_ngc_uds_socket());
                    i += 1;
                }
            }
            "--module" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("--module requires a value");
                    std::process::exit(2);
                };
                module_opt = Some(val.clone());
                i += 2;
            }
            "--blob-dir" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("--blob-dir requires a directory path");
                    std::process::exit(2);
                };
                blob_dir_opt = Some(PathBuf::from(val));
                i += 2;
            }
            _ => {
                if let Some(val) = arg.strip_prefix("--uds=") {
                    uds = Some(strip_unix_prefix(val));
                    i += 1;
                } else if let Some(val) = arg.strip_prefix("--module=") {
                    module_opt = Some(val.to_owned());
                    i += 1;
                } else if let Some(val) = arg.strip_prefix("--blob-dir=") {
                    blob_dir_opt = Some(PathBuf::from(val));
                    i += 1;
                } else {
                    eprintln!("unknown option for ngc: {arg}");
                    std::process::exit(2);
                }
            }
        }
    }

    if stdio == uds.is_some() {
        eprintln!(
            "usage: omni-utility ngc (--stdio | --uds [PATH]) [--module MOD] [--blob-dir DIR]"
        );
        std::process::exit(2);
    }

    let prefer_cwd = stdio;
    let connector = match build_ngc_connector_default(
        module_opt.as_deref(),
        blob_dir_opt.as_deref(),
        prefer_cwd,
    ) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("omni-utility ngc: {msg}");
            std::process::exit(2);
        }
    };

    // Keep thread count small so sandboxed `stdio://` spawns (`RLIMIT_NPROC = 16`)
    // never fail thread creation and boot in milliseconds.
    let rt = match tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(4)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("omni-utility ngc: failed to start runtime: {err}");
            std::process::exit(1);
        }
    };

    let module_label = module_opt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("all")
        .to_ascii_lowercase();
    let op_count = connector.description().operations.len();
    let branch_id = connector.branch_id().to_owned();

    let res = if stdio {
        rt.block_on(async move {
            let cancel = gap_server::CancellationToken::new();
            let draining = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let shutdown = Shutdown::os(draining)
                .map_err(|err| format!("failed to install shutdown handler: {err}"))?;
            let cancel_for_sig = cancel.clone();
            shutdown
                .drive(|trigger| async move {
                    let sig = tokio::spawn(async move {
                        trigger.await;
                        cancel_for_sig.cancel();
                    });
                    let out = serve_ngc_stdio(connector, cancel)
                        .await
                        .map_err(|e| format!("NGC stdio error: {e}"));
                    sig.abort();
                    out.map_err(std::io::Error::other)
                })
                .await
                .map_err(|e| e.to_string())
        })
    } else {
        #[cfg(unix)]
        {
            let sock_path = uds.expect("checked uds is Some");
            rt.block_on(async move {
                let cancel = gap_server::CancellationToken::new();
                let draining = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let shutdown = Shutdown::os(draining)
                    .map_err(|err| format!("failed to install shutdown handler: {err}"))?;
                let cancel_for_sig = cancel.clone();
                shutdown
                    .drive(|trigger| async move {
                        let sig = tokio::spawn(async move {
                            trigger.await;
                            cancel_for_sig.cancel();
                        });
                        let out = serve_ngc_uds_with_ready(&sock_path, connector, cancel, |p| {
                            let ready = serde_json::json!({
                                "status": "running",
                                "protocol": "ngc-uds",
                                "socket": p.display().to_string(),
                                "branch_id": branch_id,
                                "module": module_label,
                                "operations": op_count,
                            });
                            println!("{ready}");
                            let _ = std::io::Write::flush(&mut std::io::stdout());
                        })
                        .await
                        .map_err(|e| format!("NGC UDS error: {e}"));
                        sig.abort();
                        out.map_err(std::io::Error::other)
                    })
                    .await
                    .map_err(|e| e.to_string())
            })
        }
        #[cfg(not(unix))]
        {
            let _ = (uds, op_count, branch_id, module_label);
            Err("omni-utility ngc --uds is only supported on Unix platforms".to_owned())
        }
    };

    if let Err(msg) = res {
        eprintln!("{msg}");
        std::process::exit(1);
    }
}

fn hub_cmd(args: &[String]) {
    let Some(sub) = args.get(1).map(String::as_str) else {
        eprintln!("usage: omni-utility hub <start|status|stop> [--socket PATH] [--config PATH]");
        std::process::exit(2);
    };

    let mut socket_opt: Option<PathBuf> = None;
    let mut config_opt: Option<PathBuf> = None;
    let mut i = 2;
    while i < args.len() {
        let arg = &args[i];
        if let Some(val) = arg.strip_prefix("--socket=") {
            socket_opt = Some(strip_unix_prefix(val));
            i += 1;
        } else if arg == "--socket" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("--socket requires a path");
                std::process::exit(2);
            };
            socket_opt = Some(strip_unix_prefix(val));
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--config=") {
            config_opt = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--config" {
            let Some(val) = args.get(i + 1) else {
                eprintln!("--config requires a path");
                std::process::exit(2);
            };
            config_opt = Some(PathBuf::from(val));
            i += 2;
        } else {
            eprintln!("unknown option for hub {sub}: {arg}");
            std::process::exit(2);
        }
    }

    match sub {
        "start" => hub_start(socket_opt, config_opt),
        "status" => hub_status(socket_opt),
        "stop" => hub_stop(socket_opt),
        other => {
            eprintln!("unknown hub subcommand: {other}");
            std::process::exit(2);
        }
    }
}

fn hub_start(socket_opt: Option<PathBuf>, config_opt: Option<PathBuf>) {
    let (sf, store) = match load_server_file_or_dev_default(config_opt.as_deref()) {
        Ok(pair) => pair,
        Err((code, msg)) => {
            eprintln!("{msg}");
            std::process::exit(code);
        }
    };
    init_tracing_with_redactor(&sf.config().telemetry, Arc::clone(sf.secret_redactor()));

    let socket_path = socket_opt
        .or_else(|| {
            sf.config()
                .transport_modes
                .local_ipc
                .unix_socket
                .as_deref()
                .map(strip_unix_prefix)
        })
        .unwrap_or_else(default_local_ipc_socket);

    if let Err(msg) = ensure_private_socket_dir(&socket_path) {
        eprintln!("{msg}");
        std::process::exit(1);
    }
    let pid_path = pid_file_for_socket(&socket_path);

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let exit_code = rt.block_on(async {
        let gw = match build_omni_utility_gateway(sf, store).await {
            Ok(gw) => gw,
            Err(e) => {
                eprintln!("failed to build gateway: {e}");
                return 1;
            }
        };

        let mut ipc_cfg = LocalIpcModeConfig {
            enabled: true,
            unix_socket: Some(socket_path.to_string_lossy().into_owned()),
            ..gw.assembled().config.transport_modes.local_ipc.clone()
        };
        ipc_cfg.enabled = true;

        let status = match gw.transport_controller().enable_local_ipc(ipc_cfg).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!(
                    "failed to enable local_ipc on {}: {e}",
                    socket_path.display()
                );
                return 1;
            }
        };

        if let Err(e) = std::fs::write(&pid_path, format!("{}\n", std::process::id())) {
            eprintln!("failed to write PID file {}: {e}", pid_path.display());
            gw.transport_controller().shutdown().await;
            return 1;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = std::fs::set_permissions(&pid_path, std::fs::Permissions::from_mode(0o600));
        }

        tracing::info!(
            pid = std::process::id(),
            socket = %socket_path.display(),
            pid_file = %pid_path.display(),
            "omni-utility hub listening"
        );
        println!(
            "{}",
            serde_json::json!({
                "status": "running",
                "pid": std::process::id(),
                "socket": socket_path,
                "pid_file": pid_path,
                "local_ipc": status.local_ipc,
            })
        );
        let _ = std::io::stdout().flush();

        let shutdown = match Shutdown::os(Arc::clone(&gw.assembled().draining)) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("failed to register OS signal handler: {e}");
                gw.transport_controller().shutdown().await;
                let _ = std::fs::remove_file(&pid_path);
                return 1;
            }
        };
        let ctrl = Arc::clone(gw.transport_controller());
        let res = shutdown
            .drive(|trigger| async move {
                trigger.await;
                ctrl.shutdown().await;
                Ok(())
            })
            .await;

        let _ = std::fs::remove_file(&pid_path);
        match res {
            Ok(()) => 0,
            Err(gap_server::run::RunError::ForcedShutdown { exit_code }) => {
                gw.transport_controller().shutdown().await;
                exit_code
            }
            Err(e) => {
                eprintln!("hub shutdown error: {e}");
                gw.transport_controller().shutdown().await;
                1
            }
        }
    });

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}

fn read_pid_file(pid_path: &Path) -> Option<u32> {
    std::fs::read_to_string(pid_path)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|&pid| pid > 1)
}

#[cfg(unix)]
type HubProbeResult = (
    bool,
    Option<u64>,
    Option<String>,
    Option<&'static str>,
    Option<String>,
);

#[cfg(unix)]
fn extract_probe_fields(resp: &gap_core::traits::GraphqlResponse) -> (Option<u64>, Option<String>) {
    let tn = resp
        .data
        .as_ref()
        .and_then(|d| d.get("__typename"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let gen = resp
        .data
        .as_ref()
        .and_then(|d| d.pointer("/gap/metaGraph/generation"))
        .and_then(serde_json::Value::as_u64);
    (gen, tn)
}

#[cfg(unix)]
async fn probe_hub_framing(socket_path: &Path, binary: bool) -> Result<HubProbeResult, String> {
    let mut client = LocalIpcClient::connect_unix(socket_path)
        .await
        .map_err(|e| e.to_string())?;
    let framing = if binary { "gapb-v1" } else { "ndjson" };
    let req = GraphqlRequest {
        query: Some("{ __typename gap { metaGraph { generation } } }".to_owned()),
        operation_name: None,
        variables: serde_json::Map::new(),
        extensions: serde_json::Map::new(),
    };
    let first = if binary {
        client.execute_binary(&req).await
    } else {
        client.execute(&req).await
    }
    .map_err(|e| e.to_string())?;

    if first.errors.is_empty() {
        let (gen, tn) = extract_probe_fields(&first);
        return Ok((true, gen, tn, Some(framing), None));
    }

    let fallback_req = GraphqlRequest {
        query: Some("{ __typename }".to_owned()),
        operation_name: None,
        variables: serde_json::Map::new(),
        extensions: serde_json::Map::new(),
    };
    let second = if binary {
        client.execute_binary(&fallback_req).await
    } else {
        client.execute(&fallback_req).await
    }
    .map_err(|e| e.to_string())?;

    if second.errors.is_empty() {
        let (_, tn) = extract_probe_fields(&second);
        Ok((true, None, tn, Some(framing), None))
    } else {
        Ok((
            false,
            None,
            None,
            Some(framing),
            Some(
                second
                    .errors
                    .first()
                    .map_or_else(|| "probe error".to_owned(), |e| e.message().to_owned()),
            ),
        ))
    }
}

fn hub_status(socket_opt: Option<PathBuf>) {
    let socket_path = socket_opt.unwrap_or_else(default_local_ipc_socket);
    let pid_path = pid_file_for_socket(&socket_path);
    let pid = read_pid_file(&pid_path);

    #[cfg(unix)]
    let (alive, generation, typename, framing, error) = if !socket_path.exists() {
        (
            false,
            None,
            None,
            None,
            Some("socket does not exist".to_owned()),
        )
    } else {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            match probe_hub_framing(&socket_path, true).await {
                Ok(res) => res,
                Err(_) => match probe_hub_framing(&socket_path, false).await {
                    Ok(res) => res,
                    Err(err) => (false, None, None, None, Some(err)),
                },
            }
        })
    };

    #[cfg(not(unix))]
    let (alive, generation, typename, framing, error): (
        bool,
        Option<u64>,
        Option<String>,
        Option<&'static str>,
        Option<String>,
    ) = (
        false,
        None,
        None,
        None,
        Some("Unix domain socket IPC is unavailable on this OS".to_owned()),
    );

    println!(
        "{}",
        serde_json::json!({
            "alive": alive,
            "socket": socket_path,
            "pid": pid,
            "pid_file": pid_path,
            "snapshot_generation": generation,
            "typename": typename,
            "framing": framing,
            "error": error,
        })
    );
    if !alive {
        std::process::exit(1);
    }
}

fn hub_stop(socket_opt: Option<PathBuf>) {
    let socket_path = socket_opt.unwrap_or_else(default_local_ipc_socket);
    let pid_path = pid_file_for_socket(&socket_path);

    let Some(pid) = read_pid_file(&pid_path) else {
        let mut cleaned_stale = false;
        if socket_path.exists() {
            let _ = std::fs::remove_file(&socket_path);
            cleaned_stale = true;
        }
        if pid_path.exists() {
            let _ = std::fs::remove_file(&pid_path);
            cleaned_stale = true;
        }
        println!(
            "{}",
            serde_json::json!({
                "stopped": false,
                "cleaned_stale": cleaned_stale,
                "socket": socket_path,
                "pid_file": pid_path,
            })
        );
        return;
    };

    #[cfg(unix)]
    {
        let kill_out = std::process::Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .output();
        match kill_out {
            Ok(out) if out.status.success() => {
                let deadline = Instant::now() + Duration::from_secs(3);
                while Instant::now() < deadline && (pid_path.exists() || socket_path.exists()) {
                    let alive = std::process::Command::new("kill")
                        .args(["-0", &pid.to_string()])
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status()
                        .is_ok_and(|s| s.success());
                    if !alive {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                let _ = std::fs::remove_file(&pid_path);
                let _ = std::fs::remove_file(&socket_path);
                println!(
                    "{}",
                    serde_json::json!({
                        "stopped": true,
                        "pid": pid,
                        "socket": socket_path,
                        "pid_file": pid_path,
                    })
                );
            }
            Ok(_) => {
                let _ = std::fs::remove_file(&pid_path);
                let _ = std::fs::remove_file(&socket_path);
                println!(
                    "{}",
                    serde_json::json!({
                        "stopped": false,
                        "cleaned_stale": true,
                        "stale_pid": pid,
                        "socket": socket_path,
                        "pid_file": pid_path,
                    })
                );
            }
            Err(e) => {
                eprintln!("failed to signal pid {pid}: {e}");
                std::process::exit(1);
            }
        }
    }

    #[cfg(not(unix))]
    {
        let _ = pid;
        eprintln!("omni-utility hub stop is only supported on Unix platforms");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::FramingMode;

    #[test]
    fn framing_mode_parses_variants_and_rejects_unknown() {
        assert_eq!(FramingMode::parse("auto").unwrap(), FramingMode::Auto);
        assert_eq!(FramingMode::parse("json").unwrap(), FramingMode::Json);
        assert_eq!(FramingMode::parse("ndjson").unwrap(), FramingMode::Json);
        assert_eq!(FramingMode::parse("binary").unwrap(), FramingMode::Binary);
        assert_eq!(FramingMode::parse("gapb").unwrap(), FramingMode::Binary);
        assert!(FramingMode::parse("xml").is_err());
        assert!(FramingMode::parse("").is_err());
    }
}
