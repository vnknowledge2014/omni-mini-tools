use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gap_core::config::A2aRuntimeProfile;
use gap_core::context::RequestContext;
use gap_core::error::{clamp_error_message, ErrorCode, GapError, GapResult};
use gap_core::snapshot::TrustTier;
use gap_core::traits::BoxFuture;
use gap_sec::json::JsonValue;
use gap_sec::vault::Redactor;
use gap_server::{
    A2aArtifact, A2aMessage, A2aPart, A2aRole, A2aTask, A2aTaskState, A2aTaskStatus,
    A2aTextAgentHandler, FleetHardwareLoad, FleetRuntimeDescriptor, FleetRuntimeProvider,
    InboundSendRequest, Uuid,
};
use omni_utility_agent::{
    can_execute_direct_fast_path, describe as describe_tool, execute_meta_with_options,
    is_prompt_injection, resolve_fast_provider, resolve_fast_timeout_secs, resolve_provider_chain,
    run_llm_with_meta_executor_with_options, should_route_to_fast_llm, LlmLoopOptions,
    ProviderConfig, System1, DEFAULT_FAST_TIER_TIMEOUT_SECS, DEFAULT_MAX_TOOL_OUTPUT_CHARS,
};
use omni_utility_core::{
    get as get_tool_meta, search_tools, Artifact, ErrorCode as ToolErrorCode, ExecuteOptions,
    ToolError, DEFAULT_MAX_OUTPUT_BYTES, MAX_BATCH_SIZE, MAX_TASK_STEPS,
};
use omni_utility_tools::schemas::input_spec;
use omni_utility_tools::{execute as execute_tool, is_network_slug, module_for_slug};
use serde_json::{json, Value};

use crate::artifact_store::{project_artifacts, OmniUtilityArtifactStore};
use crate::connector::{META_OPS, SHARDED_BRANCHES};

const DEFAULT_FLEET_NODE_ID: &str = "omni-utility-gateway";

/// Default routing confidence threshold above which A2A text messages execute directly.
pub const DEFAULT_A2A_CONFIDENCE_THRESHOLD: f64 = 0.75;

/// Default maximum LLM turns allowed inside A2A embedded-agent escalation.
pub const DEFAULT_A2A_MAX_TURNS: usize = 8;

const DEFAULT_A2A_SYSTEM_PROMPT: &str = "You are the Omni Utility assistant. Use only the 5 `omni_utility_*` meta-tools. Do not invent slugs. Do not access the external network directly (`http-request` requires separate T1 approval).";

/// In-process A2A text agent powered by Omni Utility's hybrid System-1 router, optional embedded
/// multi-turn LLM loop, and sandboxed executor (`allow_fs = false`, T1 network tools blocked).
///
/// High-confidence matches execute inside `tokio::task::spawn_blocking` with `allow_fs = false`.
/// Network mutations (`http-request`) never bypass Cedar four-eyes approval. When LLM providers
/// are configured (via `OMNI_UTILITY_A2A_LLM=1` or [`Self::with_llm_providers`]), low-confidence
/// or escalated intents run [`run_llm_with_meta_executor`] without re-running System-1; otherwise
/// they return `Ok(None)` so GAP falls back cleanly to `gap.resolve`.
#[derive(Debug, Clone)]
pub struct OmniUtilityA2aTextAgent {
    artifact_store: Arc<OmniUtilityArtifactStore>,
    threshold: f64,
    system1: System1,
    llm_providers: Vec<ProviderConfig>,
    fast_provider: Option<ProviderConfig>,
    fast_timeout: Duration,
    max_turns: usize,
}

impl OmniUtilityA2aTextAgent {
    /// Creates a new A2A text handler backed by `artifact_store`.
    pub fn new(artifact_store: Arc<OmniUtilityArtifactStore>) -> Self {
        let (llm_providers, fast_provider, fast_timeout) =
            if std::env::var("OMNI_UTILITY_A2A_LLM").is_ok_and(|v| v.trim() == "1") {
                let chain = resolve_provider_chain(None, None, None, &[]).unwrap_or_default();
                let fast = resolve_fast_provider(None, None, chain.first())
                    .ok()
                    .flatten();
                let timeout = Duration::from_secs(resolve_fast_timeout_secs());
                (chain, fast, timeout)
            } else {
                (
                    Vec::new(),
                    None,
                    Duration::from_secs(DEFAULT_FAST_TIER_TIMEOUT_SECS),
                )
            };
        Self {
            artifact_store,
            threshold: DEFAULT_A2A_CONFIDENCE_THRESHOLD,
            system1: System1::from_env(),
            llm_providers,
            fast_provider,
            fast_timeout,
            max_turns: DEFAULT_A2A_MAX_TURNS,
        }
    }

    /// Overrides the routing confidence threshold required for direct execution.
    #[must_use]
    pub fn with_threshold(mut self, threshold: f64) -> Self {
        self.threshold = threshold;
        self
    }

    /// Overrides the [`System1`] hybrid router used before LLM escalation.
    #[must_use]
    pub fn with_system1(mut self, system1: System1) -> Self {
        self.system1 = system1;
        self
    }

    /// Configures the ordered LLM provider fallback chain for escalated A2A intents.
    #[must_use]
    pub fn with_llm_providers(mut self, providers: Vec<ProviderConfig>) -> Self {
        self.llm_providers = providers;
        self
    }

    /// Configures an optional fast-tier LLM provider tried before the strong fallback chain.
    #[must_use]
    pub fn with_fast_provider(mut self, fast_provider: Option<ProviderConfig>) -> Self {
        self.fast_provider = fast_provider;
        self
    }

    /// Overrides the timeout applied to the optional fast-tier LLM attempt.
    #[must_use]
    pub fn with_fast_timeout(mut self, fast_timeout: Duration) -> Self {
        self.fast_timeout = fast_timeout;
        self
    }

    /// Overrides the maximum LLM turns allowed during embedded-agent escalation (`1..=16`).
    #[must_use]
    pub fn with_max_turns(mut self, max_turns: usize) -> Self {
        self.max_turns = max_turns.clamp(1, 16);
        self
    }
}

impl A2aTextAgentHandler for OmniUtilityA2aTextAgent {
    fn handle_text_message<'a>(
        &'a self,
        _ctx: &'a RequestContext,
        intent: &'a str,
        req: &'a InboundSendRequest,
    ) -> BoxFuture<'a, GapResult<Option<A2aTask>>> {
        Box::pin(async move {
            let task_id = format!("omni-utility-a2a-{}", Uuid::new_v4());
            let context_id = req
                .message
                .context_id
                .clone()
                .unwrap_or_else(|| format!("omni-utility-ctx-{}", Uuid::new_v4()));

            // 1. Prompt injection -> Rejected (never touch embeddings, Laya, or LLMs).
            if is_prompt_injection(intent) {
                return Ok(Some(build_status_task(
                    &task_id,
                    &context_id,
                    &req.message.message_id,
                    A2aTaskState::Rejected,
                    "Request rejected due to prompt injection pattern",
                )));
            }

            // 2. Black-box structured text commands (`search`, `describe`, `run <slug> <json>`).
            let trimmed = intent.trim();
            if let Some(q) = strip_command_prefix(trimmed, &["search ", "tìm ", "tim "]) {
                let hits: Vec<Value> = search_tools(q.trim(), None, 10)
                    .into_iter()
                    .map(|h| {
                        let is_net = is_network_slug(&h.slug);
                        let module = module_for_slug(&h.slug).unwrap_or("unknown");
                        let branch = if is_net {
                            "omni_utility_net".to_owned()
                        } else {
                            format!("omni_utility_{module}")
                        };
                        let spec = input_spec(&h.slug);
                        json!({
                            "slug": h.slug,
                            "field": h.slug.replace('-', "_"),
                            "name": h.name,
                            "category": h.category,
                            "description": h.description,
                            "score": h.score,
                            "branch": branch,
                            "requires_approval": is_net,
                            "key_summary": spec.key_summary,
                        })
                    })
                    .collect();
                let payload = json!({ "ok": true, "query": q.trim(), "hits": hits });
                return build_json_task(
                    &task_id,
                    &context_id,
                    &req.message.message_id,
                    "search",
                    &format!("Found {} tools for `{}`", hits.len(), q.trim()),
                    &payload,
                )
                .map(Some);
            }
            if let Some(raw_slug) =
                strip_command_prefix(trimmed, &["describe ", "mô tả ", "mo ta "])
            {
                let normalized = normalize_slug_candidate(raw_slug);
                return match describe_tool(&normalized) {
                    Ok(payload) => build_json_task(
                        &task_id,
                        &context_id,
                        &req.message.message_id,
                        &normalized,
                        &format!("Description of tool `{normalized}`"),
                        &payload,
                    )
                    .map(Some),
                    Err(err) => Ok(Some(build_status_task(
                        &task_id,
                        &context_id,
                        &req.message.message_id,
                        A2aTaskState::Failed,
                        &clamp_error_message(format!("{normalized}: {}", err.message)),
                    ))),
                };
            }
            if let Some((slug, input)) = parse_explicit_run_command(trimmed) {
                // Never bypass T1 Cedar + four-eyes approval for external HTTP network requests.
                if is_network_slug(&slug) {
                    return Ok(None);
                }
                let store = Arc::clone(&self.artifact_store);
                let slug_exec = slug.clone();
                let exec_res = tokio::task::spawn_blocking(move || {
                    let opts = ExecuteOptions {
                        allow_fs: false,
                        ..ExecuteOptions::default()
                    };
                    let out = execute_tool(&slug_exec, &input, &opts)?;
                    let projected = project_artifacts(
                        &out.artifacts,
                        &store,
                        opts.base64,
                        DEFAULT_MAX_OUTPUT_BYTES / 2,
                    )?;
                    Ok::<_, ToolError>(json!({
                        "ok": true,
                        "slug": slug_exec,
                        "result": out.result,
                        "artifacts": projected,
                        "warnings": out.warnings,
                    }))
                })
                .await
                .map_err(|e| {
                    GapError::new(ErrorCode::Internal, format!("A2A worker join error: {e}"))
                })?;

                return match exec_res {
                    Ok(payload) => build_json_task(
                        &task_id,
                        &context_id,
                        &req.message.message_id,
                        &slug,
                        &format!("Executed `{slug}`"),
                        &payload,
                    )
                    .map(Some),
                    Err(tool_err) => Ok(Some(build_status_task(
                        &task_id,
                        &context_id,
                        &req.message.message_id,
                        A2aTaskState::Failed,
                        &clamp_error_message(format!("{slug}: {}", tool_err.message)),
                    ))),
                };
            }

            // 3. Hybrid System-1 fast path (lexical + optional embeddings + optional Laya S1).
            let started = Instant::now();
            let report = self.system1.route_detailed(intent).await;
            if report.decision.reason == "prompt injection suspected" {
                return Ok(Some(build_status_task(
                    &task_id,
                    &context_id,
                    &req.message.message_id,
                    A2aTaskState::Rejected,
                    "Request rejected due to prompt injection pattern",
                )));
            }

            if !report.escalate_to_llm && report.decision.confidence >= self.threshold {
                if let Some(slug) = report
                    .decision
                    .slug
                    .as_ref()
                    .filter(|s| can_execute_direct_fast_path(s, &report.decision.input))
                    .cloned()
                {
                    // Never bypass T1 Cedar + 4-eyes approval for external HTTP network requests.
                    if is_network_slug(&slug) {
                        return Ok(None);
                    }

                    let input = report.decision.input.clone();
                    let confidence = report.decision.confidence;
                    let store = Arc::clone(&self.artifact_store);
                    let slug_exec = slug.clone();

                    let exec_res = tokio::task::spawn_blocking(move || {
                        let opts = ExecuteOptions {
                            allow_fs: false,
                            ..ExecuteOptions::default()
                        };
                        let out = execute_tool(&slug_exec, &input, &opts)?;
                        let projected = project_artifacts(
                            &out.artifacts,
                            &store,
                            opts.base64,
                            DEFAULT_MAX_OUTPUT_BYTES / 2,
                        )?;
                        Ok::<_, ToolError>(json!({
                            "ok": true,
                            "slug": slug_exec,
                            "tier": "direct",
                            "confidence": confidence,
                            "result": out.result,
                            "artifacts": projected,
                            "warnings": out.warnings,
                        }))
                    })
                    .await
                    .map_err(|e| {
                        GapError::new(ErrorCode::Internal, format!("A2A worker join error: {e}"))
                    })?;

                    return match exec_res {
                        Ok(mut payload) => {
                            if let Some(obj) = payload.as_object_mut() {
                                obj.insert(
                                    "latency_ms".to_owned(),
                                    json!(started.elapsed().as_millis() as u64),
                                );
                            }
                            build_json_task(
                                &task_id,
                                &context_id,
                                &req.message.message_id,
                                &slug,
                                &format!("Executed `{slug}` (confidence {:.2})", confidence),
                                &payload,
                            )
                            .map(Some)
                        }
                        Err(tool_err) => {
                            let msg =
                                clamp_error_message(format!("{}: {}", slug, tool_err.message));
                            Ok(Some(build_status_task(
                                &task_id,
                                &context_id,
                                &req.message.message_id,
                                A2aTaskState::Failed,
                                &msg,
                            )))
                        }
                    };
                }
            }

            // 4. Optional multi-turn LLM loop without re-running System-1/Laya.
            // `allow_network_tools = false` enforces INV-05 (no T1 network tools in pre-routed block).
            if !self.llm_providers.is_empty() {
                let pre = self
                    .system1
                    .pre_route_tools(intent, Some(&report), false, 5)
                    .await;
                let prefer_fast_tier =
                    should_route_to_fast_llm(intent, &report, self.fast_provider.is_some());
                let loop_opts = LlmLoopOptions {
                    pre_routed_block: (!pre.prompt_block.trim().is_empty())
                        .then_some(pre.prompt_block),
                    fast_provider: self.fast_provider.clone(),
                    fast_timeout: self.fast_timeout,
                    prefer_fast_tier,
                    max_tool_output_chars: DEFAULT_MAX_TOOL_OUTPUT_CHARS,
                };
                let pre_routed_slugs = pre.slugs;
                let s1_reranked = pre.reranked_by_s1;
                let collected_artifacts: Arc<Mutex<Vec<Artifact>>> =
                    Arc::new(Mutex::new(Vec::new()));
                let artifact_bytes: Arc<Mutex<usize>> = Arc::new(Mutex::new(0));
                let collected_warnings: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

                let loop_res = run_llm_with_meta_executor_with_options(
                    &self.llm_providers,
                    DEFAULT_A2A_SYSTEM_PROMPT,
                    intent,
                    self.max_turns,
                    &loop_opts,
                    |name, args| {
                        let arts = Arc::clone(&collected_artifacts);
                        let bytes = Arc::clone(&artifact_bytes);
                        let warns = Arc::clone(&collected_warnings);
                        async move {
                            let joined = tokio::task::spawn_blocking(move || {
                                let opts = ExecuteOptions {
                                    allow_fs: false,
                                    ..ExecuteOptions::default()
                                };
                                execute_a2a_meta_capturing(&name, &args, &opts, &arts, &bytes, &warns)
                            })
                            .await;
                            match joined {
                                Ok(Ok(val)) => val,
                                Ok(Err(err)) => json!({ "ok": false, "error": err }),
                                Err(join_err) => json!({
                                    "ok": false,
                                    "error": {
                                        "code": "INTERNAL",
                                        "message": format!("A2A meta-tool worker join error: {join_err}"),
                                    }
                                }),
                            }
                        }
                    },
                )
                .await;

                return match loop_res {
                    Ok(res) => {
                        let raw_artifacts = collected_artifacts
                            .lock()
                            .map(|mut guard| std::mem::take(&mut *guard))
                            .unwrap_or_default();
                        let warnings = collected_warnings
                            .lock()
                            .map(|mut guard| std::mem::take(&mut *guard))
                            .unwrap_or_default();
                        let store = Arc::clone(&self.artifact_store);
                        let projected_res = tokio::task::spawn_blocking(move || {
                            project_artifacts(
                                &raw_artifacts,
                                &store,
                                false,
                                DEFAULT_MAX_OUTPUT_BYTES / 2,
                            )
                        })
                        .await
                        .map_err(|e| {
                            GapError::new(
                                ErrorCode::Internal,
                                format!("A2A artifact projection join error: {e}"),
                            )
                        })?;

                        let projected = match projected_res {
                            Ok(list) => list,
                            Err(err) => {
                                let msg = clamp_error_message(scrub_a2a_error(
                                    &err.message,
                                    &self.llm_providers,
                                ));
                                return Ok(Some(build_status_task(
                                    &task_id,
                                    &context_id,
                                    &req.message.message_id,
                                    A2aTaskState::Failed,
                                    &msg,
                                )));
                            }
                        };

                        let fallback_errors: Vec<String> = res
                            .fallback_errors
                            .iter()
                            .map(|e| scrub_a2a_error(e, &self.llm_providers))
                            .collect();
                        let summary = if res.answer.trim().is_empty() {
                            format!("Completed via {} ({})", res.provider, res.model)
                        } else {
                            res.answer.clone()
                        };
                        let payload = json!({
                            "ok": true,
                            "mode": "llm",
                            "tier": res.tier,
                            "pre_routed_slugs": pre_routed_slugs,
                            "s1_reranked": s1_reranked,
                            "latency_ms": started.elapsed().as_millis() as u64,
                            "provider": res.provider,
                            "model": res.model,
                            "turns": res.turns,
                            "tool_calls_executed": res.tool_calls_executed,
                            "answer": res.answer,
                            "artifacts": projected,
                            "warnings": warnings,
                            "fallback_errors": fallback_errors,
                        });
                        build_json_task(
                            &task_id,
                            &context_id,
                            &req.message.message_id,
                            "omni-utility-agent",
                            &summary,
                            &payload,
                        )
                        .map(Some)
                    }
                    Err(err) => {
                        let msg = clamp_error_message(scrub_a2a_error(&err, &self.llm_providers));
                        Ok(Some(build_status_task(
                            &task_id,
                            &context_id,
                            &req.message.message_id,
                            A2aTaskState::Failed,
                            &msg,
                        )))
                    }
                };
            }

            // 5. Backwards-compatible fallback to GAP `gap.resolve`.
            Ok(None)
        })
    }
}

fn scrub_a2a_error(raw: &str, providers: &[ProviderConfig]) -> String {
    let mut scrubbed = raw.to_owned();
    for provider in providers {
        if let Some(key) = provider.api_key.as_deref() {
            if !key.is_empty() {
                scrubbed = scrubbed.replace(key, "[REDACTED]");
            }
        }
    }
    Redactor::new().redact_error_message(&scrubbed)
}

fn network_denied_error(slug: &str) -> ToolError {
    ToolError::new(
        ToolErrorCode::NetworkDenied,
        format!("NETWORK_APPROVAL_REQUIRED: tool `{slug}` requires network access approval"),
    )
}

fn merge_a2a_execute_options(base: &ExecuteOptions, raw: Option<&Value>) -> ExecuteOptions {
    let mut merged = base.clone();
    if let Some(obj) = raw.and_then(Value::as_object) {
        if let Some(locale) = obj
            .get("locale")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            merged.locale = locale.to_owned();
        }
        if let Some(b64) = obj.get("base64").and_then(Value::as_bool) {
            merged.base64 = b64;
        }
        if let Some(now) = obj
            .get("now")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            merged.now = Some(now.to_owned());
        }
        if let Some(limit) = obj
            .get("max_output_bytes")
            .and_then(Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
        {
            merged.max_output_bytes = limit.min(base.max_output_bytes);
        }
        if let Some(limit) = obj
            .get("max_total_artifact_bytes")
            .and_then(Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
        {
            merged.max_total_artifact_bytes = limit.min(base.max_total_artifact_bytes);
        }
    }
    // Always enforce sandboxed filesystem access inside A2A.
    merged.allow_fs = false;
    merged
}

fn format_meta_tool_output(slug: &str, out: &omni_utility_core::ToolOutput) -> Value {
    json!({
        "ok": true,
        "slug": slug,
        "result": out.result,
        "warnings": out.warnings,
        "artifacts": out.artifacts.iter().map(|a| json!({
            "filename": a.filename,
            "mime": a.mime,
            "bytes": a.bytes.len(),
        })).collect::<Vec<_>>(),
    })
}

fn push_captured_artifacts(
    new_artifacts: Vec<Artifact>,
    max_total_bytes: usize,
    artifacts: &Mutex<Vec<Artifact>>,
    artifact_bytes: &Mutex<usize>,
) -> Result<(), ToolError> {
    let added: usize = new_artifacts
        .iter()
        .try_fold(0usize, |acc, a| acc.checked_add(a.bytes.len()))
        .ok_or_else(|| {
            ToolError::new(
                ToolErrorCode::LimitExceeded,
                "total artifact size overflowed usize",
            )
        })?;
    let mut bytes_guard = artifact_bytes.lock().map_err(|_| {
        ToolError::new(
            ToolErrorCode::Internal,
            "failed to lock A2A artifact byte counter",
        )
    })?;
    let next_total = bytes_guard.checked_add(added).ok_or_else(|| {
        ToolError::new(
            ToolErrorCode::LimitExceeded,
            "total artifact size overflowed usize",
        )
    })?;
    if next_total > max_total_bytes {
        return Err(ToolError::new(
            ToolErrorCode::LimitExceeded,
            format!(
                "total artifact size exceeds limit of {max_total_bytes} bytes (needs {next_total})"
            ),
        ));
    }
    let mut arts_guard = artifacts.lock().map_err(|_| {
        ToolError::new(ToolErrorCode::Internal, "failed to lock A2A artifact store")
    })?;
    *bytes_guard = next_total;
    arts_guard.extend(new_artifacts);
    Ok(())
}

fn push_captured_warnings(new_warnings: &[String], warnings: &Mutex<Vec<String>>) {
    if !new_warnings.is_empty() {
        if let Ok(mut guard) = warnings.lock() {
            guard.extend(new_warnings.iter().cloned());
        }
    }
}

fn execute_a2a_meta_capturing(
    name: &str,
    args: &Value,
    opts: &ExecuteOptions,
    artifacts: &Mutex<Vec<Artifact>>,
    artifact_bytes: &Mutex<usize>,
    warnings: &Mutex<Vec<String>>,
) -> Result<Value, ToolError> {
    match name {
        "omni_utility_search" | "omni_utility_describe" => {
            execute_meta_with_options(name, args, opts)
        }
        "omni_utility_call" => {
            let slug = args
                .get("slug")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("slug", "missing slug"))?;
            if is_network_slug(slug) {
                return Err(network_denied_error(slug));
            }
            let input = args.get("input").unwrap_or(&Value::Null);
            let call_opts = merge_a2a_execute_options(opts, args.get("options"));
            let out = execute_tool(slug, input, &call_opts)?;
            let formatted = format_meta_tool_output(slug, &out);
            push_captured_warnings(&out.warnings, warnings);
            push_captured_artifacts(
                out.artifacts,
                opts.max_total_artifact_bytes,
                artifacts,
                artifact_bytes,
            )?;
            Ok(formatted)
        }
        "omni_utility_batch" => {
            let calls = args
                .get("calls")
                .and_then(Value::as_array)
                .ok_or_else(|| ToolError::field("calls", "missing `calls` array"))?;
            if calls.len() > MAX_BATCH_SIZE {
                return Err(ToolError::new(
                    ToolErrorCode::LimitExceeded,
                    format!(
                        "batch exceeds maximum limit of {MAX_BATCH_SIZE} calls (got {})",
                        calls.len()
                    ),
                ));
            }
            let continue_on_error = args
                .get("continue_on_error")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mut results = Vec::with_capacity(calls.len());
            for c in calls {
                let slug = c.get("slug").and_then(Value::as_str).unwrap_or("").trim();
                if is_network_slug(slug) {
                    results.push(json!({
                        "ok": false,
                        "slug": slug,
                        "error": network_denied_error(slug),
                    }));
                    if !continue_on_error {
                        break;
                    }
                    continue;
                }
                let input = c.get("input").unwrap_or(&Value::Null);
                let step_opts = merge_a2a_execute_options(opts, c.get("options"));
                match execute_tool(slug, input, &step_opts) {
                    Ok(out) => {
                        let formatted = format_meta_tool_output(slug, &out);
                        if let Err(err) = push_captured_artifacts(
                            out.artifacts,
                            opts.max_total_artifact_bytes,
                            artifacts,
                            artifact_bytes,
                        ) {
                            results.push(json!({ "ok": false, "slug": slug, "error": err }));
                            if !continue_on_error {
                                break;
                            }
                            continue;
                        }
                        push_captured_warnings(&out.warnings, warnings);
                        results.push(formatted);
                    }
                    Err(e) => {
                        results.push(json!({ "ok": false, "slug": slug, "error": e }));
                        if !continue_on_error {
                            break;
                        }
                    }
                }
            }
            Ok(json!({ "results": results }))
        }
        "omni_utility_task" => {
            execute_a2a_task_capturing(args, opts, artifacts, artifact_bytes, warnings)
        }
        _ => Err(ToolError::new(
            ToolErrorCode::NotFound,
            format!("meta-tool does not exist: {name}"),
        )),
    }
}

struct A2aTaskStep {
    id: String,
    slug: String,
    depends_on: Vec<String>,
    input: Value,
    options: Option<Value>,
}

fn execute_a2a_task_capturing(
    args: &Value,
    opts: &ExecuteOptions,
    artifacts: &Mutex<Vec<Artifact>>,
    artifact_bytes: &Mutex<usize>,
    warnings: &Mutex<Vec<String>>,
) -> Result<Value, ToolError> {
    let raw_steps = args
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| ToolError::field("steps", "missing `steps` array"))?;
    if raw_steps.len() > MAX_TASK_STEPS {
        return Err(ToolError::new(
            ToolErrorCode::LimitExceeded,
            format!(
                "pipeline exceeds maximum limit of {MAX_TASK_STEPS} steps (got {})",
                raw_steps.len()
            ),
        ));
    }
    if raw_steps.is_empty() {
        return Ok(json!({
            "status": "completed",
            "steps": [],
            "final_result": Value::Null,
        }));
    }

    let mut used_ids = HashSet::new();
    let mut steps = Vec::with_capacity(raw_steps.len());
    for (idx, raw) in raw_steps.iter().enumerate() {
        let obj = raw
            .as_object()
            .ok_or_else(|| ToolError::field("steps", format!("step #{idx} must be an object")))?;
        let slug = obj
            .get("slug")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ToolError::field("slug", format!("step #{idx} is missing a non-empty `slug`"))
            })?
            .to_owned();
        if is_network_slug(&slug) {
            return Err(network_denied_error(&slug));
        }
        let id = match obj.get("id").filter(|v| !v.is_null()) {
            Some(v) => {
                let s = v
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        ToolError::field("id", "step `id` must be a non-empty string")
                    })?;
                if s == "prev"
                    || s == "step"
                    || s.contains('/')
                    || s.chars().any(char::is_whitespace)
                {
                    return Err(ToolError::field(
                        "id",
                        format!("invalid or reserved step `id`: `{s}`"),
                    ));
                }
                if !used_ids.insert(s.to_owned()) {
                    return Err(ToolError::field(
                        "id",
                        format!("duplicate step `id`: `{s}`"),
                    ));
                }
                s.to_owned()
            }
            None => {
                let mut counter = idx;
                loop {
                    let candidate = format!("step_{counter}");
                    counter += 1;
                    if used_ids.insert(candidate.clone()) {
                        break candidate;
                    }
                }
            }
        };
        let mut depends_on = Vec::new();
        if let Some(dep_arr) = obj.get("depends_on").and_then(Value::as_array) {
            for dep in dep_arr {
                if let Some(s) = dep.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    depends_on.push(s.to_owned());
                }
            }
        }
        let input = obj
            .get("input")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| json!({}));
        let options = match obj.get("options").filter(|v| !v.is_null()) {
            Some(v) if v.is_object() => Some(v.clone()),
            Some(_) => {
                return Err(ToolError::field(
                    "options",
                    format!("step `{id}`: `options` must be an object"),
                ));
            }
            None => None,
        };
        steps.push(A2aTaskStep {
            id,
            slug,
            depends_on,
            input,
            options,
        });
    }

    // Kahn topological ordering over `depends_on`.
    let id_to_idx: HashMap<&str, usize> = steps
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.as_str(), i))
        .collect();
    let mut in_degree = vec![0usize; steps.len()];
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); steps.len()];
    for (idx, step) in steps.iter().enumerate() {
        let mut seen = HashSet::new();
        for dep in &step.depends_on {
            let Some(&dep_idx) = id_to_idx.get(dep.as_str()) else {
                return Err(ToolError::field(
                    "depends_on",
                    format!("step `{}` depends on non-existent `{dep}`", step.id),
                ));
            };
            if dep_idx == idx {
                return Err(ToolError::field(
                    "depends_on",
                    format!("step `{}` cannot depend on itself", step.id),
                ));
            }
            if seen.insert(dep_idx) {
                in_degree[idx] += 1;
                dependents[dep_idx].push(idx);
            }
        }
    }
    let mut ready = BinaryHeap::new();
    for (idx, &deg) in in_degree.iter().enumerate() {
        if deg == 0 {
            ready.push(Reverse(idx));
        }
    }
    let mut order = Vec::with_capacity(steps.len());
    while let Some(Reverse(u)) = ready.pop() {
        order.push(u);
        for &v in &dependents[u] {
            in_degree[v] -= 1;
            if in_degree[v] == 0 {
                ready.push(Reverse(v));
            }
        }
    }
    if order.len() != steps.len() {
        return Err(ToolError::field(
            "depends_on",
            "cycle detected in `depends_on` of `omni_utility_task`",
        ));
    }

    let declared_ids: HashSet<&str> = steps.iter().map(|s| s.id.as_str()).collect();
    let mut step_outputs: HashMap<String, Value> = HashMap::with_capacity(steps.len());
    let mut prev_output: Option<Value> = None;
    let mut executed_steps = Vec::with_capacity(steps.len());
    let mut final_result = Value::Null;

    for idx in order {
        let step = &steps[idx];
        let resolved_input = resolve_a2a_task_value(
            &step.input,
            prev_output.as_ref(),
            &step_outputs,
            &declared_ids,
        )?;
        let step_opts = merge_a2a_execute_options(opts, step.options.as_ref());
        let out = execute_tool(&step.slug, &resolved_input, &step_opts)?;
        let formatted = format_meta_tool_output(&step.slug, &out);
        let artifact_count = out.artifacts.len();
        push_captured_warnings(&out.warnings, warnings);
        push_captured_artifacts(
            out.artifacts,
            opts.max_total_artifact_bytes,
            artifacts,
            artifact_bytes,
        )?;
        let mut envelope = formatted;
        if let Some(obj) = envelope.as_object_mut() {
            obj.insert("id".to_owned(), json!(step.id));
            obj.insert("artifact_count".to_owned(), json!(artifact_count));
        }
        final_result = out.result;
        prev_output = Some(envelope.clone());
        step_outputs.insert(step.id.clone(), envelope.clone());
        executed_steps.push(envelope);
    }

    Ok(json!({
        "status": "completed",
        "steps": executed_steps,
        "final_result": final_result,
    }))
}

fn resolve_a2a_task_value(
    val: &Value,
    prev_output: Option<&Value>,
    step_outputs: &HashMap<String, Value>,
    declared_ids: &HashSet<&str>,
) -> Result<Value, ToolError> {
    match val {
        Value::String(raw) => {
            if let Some(expr) = raw.strip_prefix('$') {
                if expr == "prev" {
                    return prev_output.cloned().ok_or_else(|| {
                        ToolError::invalid("`$prev` is not valid on the first step")
                    });
                }
                if let Some(rest) = expr.strip_prefix("prev/") {
                    let prev = prev_output.ok_or_else(|| {
                        ToolError::invalid("`$prev` is not valid on the first step")
                    })?;
                    return prev
                        .pointer(&format!("/{rest}"))
                        .cloned()
                        .ok_or_else(|| ToolError::invalid(format!("`${expr}` not found")));
                }
                if let Some(after_step) = expr.strip_prefix("step.") {
                    if let Some((id, ptr_rest)) = after_step.split_once('/') {
                        let target = step_outputs.get(id).ok_or_else(|| {
                            ToolError::invalid(format!("step `{id}` has not run or does not exist"))
                        })?;
                        return target
                            .pointer(&format!("/{ptr_rest}"))
                            .cloned()
                            .ok_or_else(|| {
                                ToolError::invalid(format!("`/{ptr_rest}` not found in `{id}`"))
                            });
                    }
                    if let Some(target) = step_outputs.get(after_step) {
                        return Ok(target.clone());
                    }
                }
                if let Some((id, ptr_rest)) = expr.split_once('/') {
                    if declared_ids.contains(id) {
                        let target = step_outputs.get(id).ok_or_else(|| {
                            ToolError::invalid(format!("step `{id}` has not run or does not exist"))
                        })?;
                        return target
                            .pointer(&format!("/{ptr_rest}"))
                            .cloned()
                            .ok_or_else(|| {
                                ToolError::invalid(format!("`/{ptr_rest}` not found in `{id}`"))
                            });
                    }
                }
                if declared_ids.contains(expr) {
                    return step_outputs.get(expr).cloned().ok_or_else(|| {
                        ToolError::invalid(format!("step `{expr}` has not run or does not exist"))
                    });
                }
            }
            Ok(Value::String(raw.clone()))
        }
        Value::Array(arr) => arr
            .iter()
            .map(|item| resolve_a2a_task_value(item, prev_output, step_outputs, declared_ids))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Value::Object(map) => {
            let mut out = serde_json::Map::with_capacity(map.len());
            for (k, v) in map {
                out.insert(
                    k.clone(),
                    resolve_a2a_task_value(v, prev_output, step_outputs, declared_ids)?,
                );
            }
            Ok(Value::Object(out))
        }
        other => Ok(other.clone()),
    }
}

fn strip_command_prefix<'a>(text: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    for p in prefixes {
        let mut t_chars = text.char_indices();
        let p_chars = p.chars();
        let mut matched = true;
        let mut byte_end = 0usize;
        for pc in p_chars {
            let Some((idx, tc)) = t_chars.next() else {
                matched = false;
                break;
            };
            if tc.to_lowercase().ne(pc.to_lowercase()) {
                matched = false;
                break;
            }
            byte_end = idx + tc.len_utf8();
        }
        if matched {
            return Some(&text[byte_end..]);
        }
    }
    None
}

fn normalize_slug_candidate(raw: &str) -> String {
    let s = raw.trim();
    if get_tool_meta(s).is_some() {
        s.to_owned()
    } else {
        s.replace('_', "-")
    }
}

fn parse_explicit_run_command(trimmed: &str) -> Option<(String, Value)> {
    let rest = strip_command_prefix(trimmed, &["run ", "chạy ", "chay "]).unwrap_or(trimmed);
    let is_prefixed = rest.len() != trimmed.len();
    let (raw_slug, raw_args) = match rest.split_once(char::is_whitespace) {
        Some((s, a)) => (s.trim(), a.trim()),
        None => (rest.trim(), ""),
    };
    if raw_slug.is_empty() {
        return None;
    }
    let slug = normalize_slug_candidate(raw_slug);
    get_tool_meta(&slug)?;
    if raw_args.is_empty() {
        if is_prefixed {
            return Some((slug, json!({})));
        }
        return None;
    }
    let parsed: Value = serde_json::from_str(raw_args).ok()?;
    if parsed.is_object() {
        Some((slug, parsed))
    } else {
        None
    }
}

fn build_json_task(
    task_id: &str,
    context_id: &str,
    req_msg_id: &str,
    name: &str,
    summary: &str,
    payload: &Value,
) -> GapResult<A2aTask> {
    let data = to_sec_json(payload)?;
    Ok(A2aTask {
        id: task_id.to_owned(),
        context_id: context_id.to_owned(),
        status: A2aTaskStatus {
            state: A2aTaskState::Completed,
            message: Some(A2aMessage {
                message_id: format!("msg-ok-{req_msg_id}"),
                context_id: Some(context_id.to_owned()),
                task_id: Some(task_id.to_owned()),
                role: A2aRole::Agent,
                parts: vec![A2aPart::Text {
                    text: summary.to_owned(),
                    metadata: BTreeMap::new(),
                }],
                metadata: BTreeMap::new(),
                extensions: Vec::new(),
                reference_task_ids: Vec::new(),
            }),
            timestamp: None,
        },
        artifacts: vec![A2aArtifact {
            artifact_id: format!("art-{task_id}"),
            name: Some(name.to_owned()),
            description: None,
            parts: vec![A2aPart::Data {
                data,
                media_type: "application/json".to_owned(),
                metadata: BTreeMap::new(),
            }],
            metadata: BTreeMap::new(),
            extensions: Vec::new(),
        }],
        history: Vec::new(),
        metadata: BTreeMap::new(),
    })
}

fn build_status_task(
    task_id: &str,
    context_id: &str,
    req_msg_id: &str,
    state: A2aTaskState,
    text: &str,
) -> A2aTask {
    A2aTask {
        id: task_id.to_owned(),
        context_id: context_id.to_owned(),
        status: A2aTaskStatus {
            state,
            message: Some(A2aMessage {
                message_id: format!("msg-{req_msg_id}"),
                context_id: Some(context_id.to_owned()),
                task_id: Some(task_id.to_owned()),
                role: A2aRole::Agent,
                parts: vec![A2aPart::Text {
                    text: text.to_owned(),
                    metadata: BTreeMap::new(),
                }],
                metadata: BTreeMap::new(),
                extensions: Vec::new(),
                reference_task_ids: Vec::new(),
            }),
            timestamp: None,
        },
        artifacts: Vec::new(),
        history: Vec::new(),
        metadata: BTreeMap::new(),
    }
}

fn to_sec_json(val: &Value) -> GapResult<JsonValue> {
    let raw = serde_json::to_string(val).map_err(|e| {
        GapError::new(
            ErrorCode::Internal,
            format!("A2A JSON serialization failed: {e}"),
        )
    })?;
    JsonValue::parse(&raw)
}

/// Tenant-scoped `T0` [`FleetRuntimeProvider`] for GAP v2.2.0 enterprise fleet introspection
/// (`PROF-005`..`PROF-007`, `INV-09`, `INV-15`, `SEC-083`).
///
/// Emits strictly allowlisted gateway metadata sanitized via the shared secret [`Redactor`] and
/// never exposes URLs, hostnames, API keys, credentials, or raw environment variables.
#[derive(Debug, Clone)]
pub struct OmniUtilityFleetRuntimeProvider {
    node_id: String,
    profile: A2aRuntimeProfile,
    a2a_llm_enabled: bool,
    redactor: Arc<Redactor>,
}

impl OmniUtilityFleetRuntimeProvider {
    /// Constructs a new [`OmniUtilityFleetRuntimeProvider`] for `node_id` and `profile`.
    /// Falls back to `"omni-utility-gateway"` when `node_id` is blank.
    pub fn new(
        node_id: impl Into<String>,
        profile: A2aRuntimeProfile,
        a2a_llm_enabled: bool,
    ) -> Self {
        let raw_id = node_id.into();
        let trimmed = raw_id.trim();
        let resolved_id = if trimmed.is_empty() {
            DEFAULT_FLEET_NODE_ID.to_owned()
        } else {
            trimmed.to_owned()
        };
        Self {
            node_id: resolved_id,
            profile,
            a2a_llm_enabled,
            redactor: Arc::new(Redactor::new()),
        }
    }

    /// Attaches the shared secret [`Redactor`] used to sanitize emitted descriptors (`PROF-007`).
    #[must_use]
    pub fn with_redactor(mut self, redactor: Arc<Redactor>) -> Self {
        self.redactor = redactor;
        self
    }
}

impl FleetRuntimeProvider for OmniUtilityFleetRuntimeProvider {
    fn collect_fleet_runtimes<'a>(
        &'a self,
        ctx: &'a RequestContext,
    ) -> BoxFuture<'a, GapResult<Vec<FleetRuntimeDescriptor>>> {
        let profile_label = match self.profile {
            A2aRuntimeProfile::Lite => "lite",
            A2aRuntimeProfile::Enterprise => "enterprise",
        };
        let (model_family, parameter_class) = if self.a2a_llm_enabled {
            ("hybrid-s1-llm", "hybrid")
        } else {
            ("deterministic-522", "none")
        };
        let desc = FleetRuntimeDescriptor {
            node_id: self.node_id.clone(),
            tenant_id: ctx.tenant_scope().tenant().clone(),
            trust_tier: TrustTier::T0,
            provider: DEFAULT_FLEET_NODE_ID.to_owned(),
            model_family: model_family.to_owned(),
            parameter_class: parameter_class.to_owned(),
            quantization: None,
            context_window: 0,
            sampling_bounds: None,
            hardware_load: FleetHardwareLoad::default(),
            description: Some(format!(
                "Omni Utility GAP v2.2.0 gateway ({profile_label}, branches={}, tools={}, meta_ops={})",
                SHARDED_BRANCHES.len(),
                omni_utility_core::registry().len(),
                META_OPS.len(),
            )),
        }
        .sanitized_with_redactor(&self.redactor);
        Box::pin(async move { Ok(vec![desc]) })
    }
}
