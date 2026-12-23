//! Multi-approval extraction and sequential four-eyes draining helpers for GAP `ApprovalGate`
//! (`INPUT_REQUIRED`) responses across `tasks.nodes`, plural `pendingApprovals` arrays, and
//! singular `pendingApproval` fields.

use std::collections::HashSet;
use std::future::Future;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Maximum sequential approval rounds drained automatically to prevent unbounded loops.
pub const MAX_APPROVAL_ROUNDS: usize = 16;

/// GraphQL query fetching all `INPUT_REQUIRED` tasks along with their `pendingApproval` records.
pub const PENDING_APPROVALS_QUERY: &str = "query { gap { tasks(filter: { state: [INPUT_REQUIRED] }, first: 50) { nodes { id state pendingApproval { id action summary sideEffect expiresAt } } } } }";

/// One actionable approval gate item surfaced by GAP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingApprovalItem {
    pub task_id: String,
    pub approval_id: String,
    pub action: String,
    pub summary: String,
    pub side_effect: String,
    pub expires_at: String,
}

/// Record of one approval decision submitted during [`drain_task_approvals`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalDrainDecision {
    pub task_id: String,
    pub approval_id: String,
    pub approved: bool,
    pub resulting_state: String,
}

/// Summary returned after draining all pending approvals on a task/pipeline response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalDrainSummary {
    pub final_state: String,
    pub decisions: Vec<ApprovalDrainDecision>,
    pub remaining_pending: Vec<PendingApprovalItem>,
    pub last_response: Value,
}

/// Builds a `Mutation.gap.decideApproval` document and variables map.
#[must_use]
pub fn decide_approval_mutation(
    task_id: &str,
    approval_id: &str,
    approve: bool,
    note: Option<&str>,
) -> (String, Value) {
    let query = "mutation($taskId: ID!, $approvalId: ID!, $decision: ApprovalDecision!, $note: String) { gap { decideApproval(taskId: $taskId, approvalId: $approvalId, decision: $decision, note: $note) { id state pendingApproval { id action summary sideEffect expiresAt } steps { id state error { code message } } error { code message } } } }".to_owned();
    let decision = if approve { "APPROVE" } else { "DENY" };
    let vars = json!({
        "taskId": task_id,
        "approvalId": approval_id,
        "decision": decision,
        "note": note,
    });
    (query, vars)
}

/// Extracts **all** pending approvals from any GAP GraphQL, pipeline, task-list, or peer JSON response.
///
/// Handles:
/// - Plural `pendingApprovals` arrays at root, `data`, `data.gap.*`, or `result`.
/// - All entries in `data.gap.tasks.nodes[*]` (never truncating to `.first()`).
/// - Singular `data.gap.{runPipeline,submitTask,decideApproval,task}.pendingApproval`.
///
/// Results are deduplicated by `(task_id, approval_id)` while preserving encounter order.
#[must_use]
pub fn extract_pending_approvals(resp: &Value) -> Vec<PendingApprovalItem> {
    let mut out = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();

    let mut push = |item: PendingApprovalItem| {
        if item.approval_id.is_empty() {
            return;
        }
        let key = (item.task_id.clone(), item.approval_id.clone());
        if seen.insert(key) {
            out.push(item);
        }
    };

    // 1. Check plural `pendingApprovals` arrays at common locations.
    for path in [
        "/pendingApprovals",
        "/data/pendingApprovals",
        "/result/pendingApprovals",
        "/data/gap/pendingApprovals",
        "/data/gap/runPipeline/pendingApprovals",
        "/data/gap/submitTask/pendingApprovals",
        "/data/gap/decideApproval/pendingApprovals",
        "/data/gap/task/pendingApprovals",
        "/data/gap/tasks/pendingApprovals",
    ] {
        if let Some(arr) = resp.pointer(path).and_then(Value::as_array) {
            let fallback_tid = infer_task_id(resp, path);
            for entry in arr {
                if let Some(item) = parse_approval_object(entry, fallback_tid.as_deref()) {
                    push(item);
                }
            }
        }
    }

    // 2. Check all nodes in `data.gap.tasks.nodes[*]`.
    if let Some(nodes) = resp
        .pointer("/data/gap/tasks/nodes")
        .and_then(Value::as_array)
    {
        for node in nodes {
            let node_tid = node.get("id").and_then(Value::as_str);
            if let Some(pa) = node.get("pendingApproval") {
                if let Some(item) = parse_approval_object(pa, node_tid) {
                    push(item);
                }
            }
            if let Some(arr) = node.get("pendingApprovals").and_then(Value::as_array) {
                for entry in arr {
                    if let Some(item) = parse_approval_object(entry, node_tid) {
                        push(item);
                    }
                }
            }
        }
    }

    // 3. Check singular `pendingApproval` fields on GAP task/pipeline objects.
    for container_ptr in [
        "/data/gap/runPipeline",
        "/data/gap/submitTask",
        "/data/gap/decideApproval",
        "/data/gap/task",
        "/result",
    ] {
        if let Some(obj) = resp.pointer(container_ptr) {
            let tid = obj
                .get("taskId")
                .or_else(|| obj.get("id"))
                .and_then(Value::as_str);
            if let Some(pa) = obj.get("pendingApproval") {
                if let Some(item) = parse_approval_object(pa, tid) {
                    push(item);
                }
            }
        }
    }

    out
}

fn infer_task_id(resp: &Value, array_ptr: &str) -> Option<String> {
    let parent_ptr = array_ptr.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
    let parent = if parent_ptr.is_empty() {
        resp
    } else {
        resp.pointer(parent_ptr)?
    };
    parent
        .get("taskId")
        .or_else(|| parent.get("id"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn parse_approval_object(
    val: &Value,
    fallback_task_id: Option<&str>,
) -> Option<PendingApprovalItem> {
    let obj = val.as_object()?;
    let approval_id = obj
        .get("id")
        .or_else(|| obj.get("approvalId"))
        .or_else(|| obj.get("approval_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let task_id = obj
        .get("taskId")
        .or_else(|| obj.get("task_id"))
        .and_then(Value::as_str)
        .or(fallback_task_id)
        .unwrap_or("")
        .to_owned();
    Some(PendingApprovalItem {
        task_id,
        approval_id: approval_id.to_owned(),
        action: obj
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        summary: obj
            .get("summary")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        side_effect: obj
            .get("sideEffect")
            .or_else(|| obj.get("side_effect"))
            .and_then(Value::as_str)
            .unwrap_or("UNKNOWN")
            .to_owned(),
        expires_at: obj
            .get("expiresAt")
            .or_else(|| obj.get("expires_at"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
    })
}

fn extract_state(resp: &Value) -> String {
    for ptr in [
        "/data/gap/decideApproval/state",
        "/data/gap/runPipeline/state",
        "/data/gap/submitTask/state",
        "/data/gap/task/state",
        "/state",
    ] {
        if let Some(s) = resp.pointer(ptr).and_then(Value::as_str) {
            return s.to_owned();
        }
    }
    "UNKNOWN".to_owned()
}

/// Iterates over **every** pending approval in `initial_response` and any follow-up
/// `INPUT_REQUIRED` approvals emitted by subsequent `decideApproval` calls (up to
/// [`MAX_APPROVAL_ROUNDS`]), guaranteeing multi-item / multi-step irreversible pipelines
/// never drop the 2nd, 3rd, ... confirmation dialog.
pub async fn drain_task_approvals<F, Fut>(
    initial_response: Value,
    mut decide: F,
) -> Result<ApprovalDrainSummary, String>
where
    F: FnMut(PendingApprovalItem) -> Fut,
    Fut: Future<Output = Result<(bool, Value), String>>,
{
    let mut queue = extract_pending_approvals(&initial_response);
    let mut attempted: HashSet<(String, String)> = HashSet::new();
    let mut decisions = Vec::new();
    let mut last_response = initial_response;

    while !queue.is_empty() && decisions.len() < MAX_APPROVAL_ROUNDS {
        let item = queue.remove(0);
        let key = (item.task_id.clone(), item.approval_id.clone());
        if !attempted.insert(key) {
            continue;
        }
        let (approved, next_resp) = decide(item.clone()).await?;
        let resulting_state = extract_state(&next_resp);
        decisions.push(ApprovalDrainDecision {
            task_id: item.task_id,
            approval_id: item.approval_id,
            approved,
            resulting_state,
        });
        for follow_up in extract_pending_approvals(&next_resp) {
            let fkey = (follow_up.task_id.clone(), follow_up.approval_id.clone());
            if !attempted.contains(&fkey)
                && !queue.iter().any(|q| {
                    q.task_id == follow_up.task_id && q.approval_id == follow_up.approval_id
                })
            {
                queue.push(follow_up);
            }
        }
        last_response = next_resp;
    }

    let final_state = extract_state(&last_response);
    Ok(ApprovalDrainSummary {
        final_state,
        decisions,
        remaining_pending: queue,
        last_response,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_pending_approvals_collects_all_plural_and_task_nodes() {
        let plural = json!({
            "pendingApprovals": [
                { "taskId": "t1", "id": "a1", "action": "op1", "summary": "first", "sideEffect": "IRREVERSIBLE" },
                { "taskId": "t1", "id": "a2", "action": "op2", "summary": "second", "sideEffect": "IRREVERSIBLE" },
                { "taskId": "t1", "id": "a1", "action": "op1", "summary": "dup", "sideEffect": "IRREVERSIBLE" }
            ],
            "data": {
                "gap": {
                    "tasks": {
                        "nodes": [
                            { "id": "t2", "state": "INPUT_REQUIRED", "pendingApproval": { "id": "a3", "action": "op3", "summary": "third", "sideEffect": "IRREVERSIBLE", "expiresAt": "2027-01-01T00:00:00Z" } },
                            { "id": "t3", "state": "INPUT_REQUIRED", "pendingApproval": { "id": "a4", "action": "op4", "summary": "fourth", "sideEffect": "IRREVERSIBLE", "expiresAt": "2027-01-01T00:00:00Z" } }
                        ]
                    }
                }
            }
        });
        let items = extract_pending_approvals(&plural);
        let ids: Vec<(&str, &str)> = items
            .iter()
            .map(|i| (i.task_id.as_str(), i.approval_id.as_str()))
            .collect();
        assert_eq!(
            ids,
            vec![("t1", "a1"), ("t1", "a2"), ("t2", "a3"), ("t3", "a4")]
        );
    }

    #[tokio::test]
    async fn drain_task_approvals_processes_multi_stage_and_plural_approvals() {
        let initial = json!({
            "data": {
                "gap": {
                    "runPipeline": {
                        "taskId": "task-1",
                        "state": "INPUT_REQUIRED",
                        "pendingApprovals": [
                            { "id": "appr-1", "action": "gui_yeu_cau_http", "summary": "step 1", "sideEffect": "IRREVERSIBLE" },
                            { "id": "appr-2", "action": "gui_yeu_cau_http", "summary": "step 2", "sideEffect": "IRREVERSIBLE" }
                        ]
                    }
                }
            }
        });

        let summary = drain_task_approvals(initial, |item| async move {
            let next = match item.approval_id.as_str() {
                "appr-1" => json!({ "data": { "gap": { "decideApproval": { "id": "task-1", "state": "INPUT_REQUIRED", "pendingApproval": null } } } }),
                "appr-2" => json!({ "data": { "gap": { "decideApproval": { "id": "task-2", "state": "INPUT_REQUIRED", "pendingApproval": { "id": "appr-3", "action": "gui_yeu_cau_http", "summary": "step 3", "sideEffect": "IRREVERSIBLE" } } } } }),
                _ => json!({ "data": { "gap": { "decideApproval": { "id": "task-2", "state": "COMPLETED", "pendingApproval": null } } } }),
            };
            Ok((true, next))
        })
        .await
        .expect("drain succeeds");

        let decided_ids: Vec<&str> = summary
            .decisions
            .iter()
            .map(|d| d.approval_id.as_str())
            .collect();
        assert_eq!(decided_ids, vec!["appr-1", "appr-2", "appr-3"]);
        assert_eq!(summary.final_state, "COMPLETED");
        assert!(summary.remaining_pending.is_empty());
    }
}
