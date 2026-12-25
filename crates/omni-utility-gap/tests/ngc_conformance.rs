use std::sync::Arc;
use std::time::{Duration, Instant};

use gap_conformance::ngc_kit::{id, run_kit, Outcome, Profile, SkipReason, CHECKS};
use gap_core::error::NgcErrorCode;
use gap_ngc_sdk::connector::{CallScope, Connector};
use gap_ngc_sdk::core::{ServerConfig, ServerCore};
use gap_ngc_sdk::error::json_map_to_prost_struct;
use gap_ngc_sdk::testing::in_memory_grpc;
use gap_proto::ngc::v1::{CallContext, MutateRequest, MutationOutcome};
use gap_sec::vault::Redactor;
use gap_server::CancellationToken;
use omni_utility_gap::{
    OmniUtilityArtifactStore, OmniUtilityBranchConnector, OmniUtilityConnector,
};
use serde_json::{json, Map};

fn omni_utility_dev_profile() -> Profile {
    let toml_str = r#"
name = "omni-utility-ngc-conformance"

[timing]
deadline_ms = 200
grace_ms = 2000

[read]
operation = "cidr_splitter"
arguments = { input = { parts = 2 } }
key_var = "cidr"
keys = ["10.0.0.0/24", "192.168.1.0/24", "172.16.0.0/24", "192.0.2.0/24"]
failing_key = "not-a-cidr"
upstream_batch = 32

[slow]
operation = "cidr_splitter"
arguments = { input = { cidr = "__ngc_slow_probe__" } }
calls = 8

[mutate]
operation = "uuid_generator"
arguments = { input = { version = "v4" } }

[size]
operation = "cidr_splitter"
arguments = { input = { cidr = "10.0.0.0/16", parts = 512 } }
expected_total_rows = 1
resumable = false

[errors.invalid_query]
operation = "cidr_splitter"
arguments = { input = { cidr = "not-a-cidr" } }
"#;
    Profile::from_toml_str(toml_str).expect("valid conformance profile")
}

fn assert_all_applicable_checks_pass(report: &gap_conformance::ngc_kit::KitReport) {
    assert!(
        report.compatible(),
        "NGC conformance check failed:\n{}",
        report.render_text()
    );
    assert!(
        report.uncovered().is_empty(),
        "uncovered NGC checks:\n{}",
        report.render_text()
    );
    assert_eq!(report.results.len(), CHECKS.len());

    for res in &report.results {
        let expect_na = [id::PAGE_STABILITY, id::QUERY_ORDER].contains(&res.info.id);
        if expect_na {
            assert!(
                matches!(res.outcome, Outcome::Skip(SkipReason::NotApplicable(_))),
                "{}: expected NotApplicable, got {:?}",
                res.info.id,
                res.outcome
            );
        } else {
            assert_eq!(
                res.outcome,
                Outcome::Pass,
                "{}: expected Pass, got {:?} (notes: {:?})",
                res.info.id,
                res.outcome,
                res.notes
            );
        }
    }
}

#[tokio::test]
async fn omni_utility_monolithic_connector_passes_all_ngc_conformance_checks() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(OmniUtilityArtifactStore::new(dir.path()).unwrap());
    let redactor = Arc::new(Redactor::default());

    let connector = OmniUtilityConnector::with_store_and_redactor(store, redactor)
        .with_max_response_bytes(8_192)
        .with_ngc_test_slow_hook(true);

    let core = Arc::new(ServerCore::new(
        connector,
        ServerConfig::default().with_max_in_flight(64),
    ));
    let (client, _handle) = in_memory_grpc(core);

    let profile = omni_utility_dev_profile();
    let report = run_kit(&client, &profile).await;
    assert_all_applicable_checks_pass(&report);
}

#[tokio::test]
async fn omni_utility_sharded_dev_branch_connector_passes_all_ngc_conformance_checks() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(OmniUtilityArtifactStore::new(dir.path()).unwrap());
    let redactor = Arc::new(Redactor::default());

    let connector = OmniUtilityBranchConnector::for_module("dev", store, redactor)
        .unwrap()
        .with_max_response_bytes(8_192)
        .with_ngc_test_slow_hook(true);

    let core = Arc::new(ServerCore::new(
        connector,
        ServerConfig::default().with_max_in_flight(64),
    ));
    let (client, _handle) = in_memory_grpc(core);

    let profile = omni_utility_dev_profile();
    let report = run_kit(&client, &profile).await;
    assert_all_applicable_checks_pass(&report);
}

#[tokio::test]
async fn mutate_validates_dry_run_and_detects_idempotency_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(OmniUtilityArtifactStore::new(dir.path()).unwrap());
    let redactor = Arc::new(Redactor::default());
    let conn = OmniUtilityBranchConnector::for_module("dev", store, redactor).unwrap();

    let scope = || CallScope {
        deadline: (Instant::now() + Duration::from_secs(5)).into(),
        cancel: CancellationToken::new(),
        request_id: String::new(),
        tenant_id: "omni-utility".to_owned(),
        traceparent: String::new(),
        metadata: Default::default(),
    };

    // 1. dry_run rejects unknown operation with NotFound BEFORE OutcomeDryRun.
    let unknown_dry = conn
        .mutate(
            MutateRequest {
                operation: "no_such_tool".to_owned(),
                dry_run: true,
                ..MutateRequest::default()
            },
            scope(),
        )
        .await
        .expect_err("unknown op dry_run must fail");
    assert_eq!(unknown_dry.code, NgcErrorCode::NotFound);

    // 2. dry_run rejects malformed `input` (non-object) BEFORE OutcomeDryRun.
    let mut bad_args = Map::new();
    bad_args.insert("input".to_owned(), json!("not-an-object"));
    let bad_dry = conn
        .mutate(
            MutateRequest {
                operation: "uuid_generator".to_owned(),
                arguments: Some(json_map_to_prost_struct(&bad_args)),
                dry_run: true,
                ..MutateRequest::default()
            },
            scope(),
        )
        .await
        .expect_err("invalid args dry_run must fail");
    assert_eq!(bad_dry.code, NgcErrorCode::InvalidArgument);

    // 3. Valid idempotency replay & Conflict on arg mismatch.
    let mut args_v4 = Map::new();
    args_v4.insert("input".to_owned(), json!({"version": "v4"}));
    let ctx = Some(CallContext {
        tenant_id: "omni-utility".to_owned(),
        idempotency_key: "idem-key-1".to_owned(),
        ..CallContext::default()
    });

    let first = conn
        .mutate(
            MutateRequest {
                operation: "uuid_generator".to_owned(),
                arguments: Some(json_map_to_prost_struct(&args_v4)),
                ctx: ctx.clone(),
                ..MutateRequest::default()
            },
            scope(),
        )
        .await
        .unwrap();
    assert_eq!(first.outcome, MutationOutcome::OutcomeApplied as i32);
    assert!(!first.was_replayed);

    let replay = conn
        .mutate(
            MutateRequest {
                operation: "uuid_generator".to_owned(),
                arguments: Some(json_map_to_prost_struct(&args_v4)),
                ctx: ctx.clone(),
                ..MutateRequest::default()
            },
            scope(),
        )
        .await
        .unwrap();
    assert!(replay.was_replayed);
    assert_eq!(replay.result, first.result);

    let mut args_v7 = Map::new();
    args_v7.insert("input".to_owned(), json!({"version": "v7"}));
    let conflict = conn
        .mutate(
            MutateRequest {
                operation: "uuid_generator".to_owned(),
                arguments: Some(json_map_to_prost_struct(&args_v7)),
                ctx,
                ..MutateRequest::default()
            },
            scope(),
        )
        .await
        .expect_err("reusing idempotency key with different args must fail Conflict");
    assert_eq!(conflict.code, NgcErrorCode::Conflict);
}
