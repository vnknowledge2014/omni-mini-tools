use std::collections::BTreeMap;
use std::sync::Arc;

use gap_core::context::RequestContext;
use gap_core::error::{clamp_error_message, ErrorCode, GapError, GapResult};
use gap_core::traits::BoxFuture;
use gap_sec::json::JsonValue;
use gap_server::{
    A2aArtifact, A2aMessage, A2aPart, A2aRole, A2aTask, A2aTaskState, A2aTaskStatus,
    A2aTextAgentHandler, InboundSendRequest, Uuid,
};
use omni_utility_agent::{describe as describe_tool, is_prompt_injection, route};
use omni_utility_core::{
    get as get_tool_meta, search_tools, ExecuteOptions, DEFAULT_MAX_OUTPUT_BYTES,
};
use omni_utility_tools::schemas::input_spec;
use omni_utility_tools::{execute as execute_tool, is_network_slug, module_for_slug};
use serde_json::{json, Value};

use crate::artifact_store::{project_artifacts, OmniUtilityArtifactStore};

/// Default routing confidence threshold above which A2A text messages execute directly.
pub const DEFAULT_A2A_CONFIDENCE_THRESHOLD: f64 = 0.75;

/// In-process A2A text agent powered by Omni Utility's bilingual router and sandboxed executor.
///
/// High-confidence matches execute inside `tokio::task::spawn_blocking` with `allow_fs = false`.
/// Network mutations (`gui-yeu-cau-http`) and low-confidence intents return `Ok(None)` so GAP
/// falls back cleanly to `gap.resolve` and Cedar policy enforcement.
#[derive(Debug, Clone)]
pub struct OmniUtilityA2aTextAgent {
    artifact_store: Arc<OmniUtilityArtifactStore>,
    threshold: f64,
}

impl OmniUtilityA2aTextAgent {
    /// Creates a new A2A text handler backed by `artifact_store`.
    pub fn new(artifact_store: Arc<OmniUtilityArtifactStore>) -> Self {
        Self {
            artifact_store,
            threshold: DEFAULT_A2A_CONFIDENCE_THRESHOLD,
        }
    }

    /// Overrides the routing confidence threshold required for direct execution.
    #[must_use]
    pub fn with_threshold(mut self, threshold: f64) -> Self {
        self.threshold = threshold;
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

            if is_prompt_injection(intent) {
                return Ok(Some(build_status_task(
                    &task_id,
                    &context_id,
                    &req.message.message_id,
                    A2aTaskState::Rejected,
                    "Từ chối yêu cầu có dấu hiệu prompt injection / Request rejected due to prompt injection pattern",
                )));
            }

            // Black-box structured text commands (`search`, `describe`, `run <slug> <json>`).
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
                    &format!("Tìm thấy {} công cụ cho `{}`", hits.len(), q.trim()),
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
                        &format!("Mô tả công cụ `{normalized}`"),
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
                    Ok::<_, omni_utility_core::ToolError>(json!({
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
                        &format!("Đã thực thi `{slug}`"),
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

            let decision = route(intent);
            let Some(slug) = decision.slug else {
                return Ok(None);
            };
            if decision.confidence < self.threshold {
                return Ok(None);
            }
            // Never bypass T1 Cedar + 4-eyes approval for external HTTP network requests.
            if is_network_slug(&slug) {
                return Ok(None);
            }

            let input = decision.input;
            let confidence = decision.confidence;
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
                Ok::<_, omni_utility_core::ToolError>(json!({
                    "ok": true,
                    "slug": slug_exec,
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

            match exec_res {
                Ok(payload) => {
                    let data = to_sec_json(&payload)?;
                    let summary = format!("Đã thực thi `{slug}` (confidence {:.2})", confidence);
                    Ok(Some(A2aTask {
                        id: task_id.clone(),
                        context_id: context_id.clone(),
                        status: A2aTaskStatus {
                            state: A2aTaskState::Completed,
                            message: Some(A2aMessage {
                                message_id: format!("msg-ok-{}", req.message.message_id),
                                context_id: Some(context_id),
                                task_id: Some(task_id.clone()),
                                role: A2aRole::Agent,
                                parts: vec![A2aPart::Text {
                                    text: summary,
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
                            name: Some(slug),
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
                    }))
                }
                Err(tool_err) => {
                    let msg = clamp_error_message(format!("{}: {}", slug, tool_err.message));
                    Ok(Some(build_status_task(
                        &task_id,
                        &context_id,
                        &req.message.message_id,
                        A2aTaskState::Failed,
                        &msg,
                    )))
                }
            }
        })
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
