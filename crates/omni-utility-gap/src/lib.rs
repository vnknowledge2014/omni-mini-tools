//! Graph Agent Protocol (`GAP`) v2.2.0 integration for Omni Utility's 522 tools and 5 meta-ops.
#![forbid(unsafe_code)]

pub mod a2a;
pub mod approvals;
pub mod artifact_store;
pub mod connector;
pub mod decide;
pub mod doctor;
pub mod gateway;
pub mod ngc_serve;

pub use a2a::{OmniUtilityA2aTextAgent, OmniUtilityFleetRuntimeProvider};
pub use approvals::{
    decide_approval_mutation, drain_task_approvals, extract_pending_approvals,
    ApprovalDrainDecision, ApprovalDrainSummary, PendingApprovalItem, MAX_APPROVAL_ROUNDS,
    PENDING_APPROVALS_QUERY,
};
pub use artifact_store::{serve_artifact, OmniUtilityArtifactStore};
pub use connector::{
    branch_specs, operation_names, slug_to_field, BranchSpec, OmniUtilityBranchConnector,
    OmniUtilityConnector, META_OPS, SHARDED_BRANCHES,
};
pub use decide::OmniUtilityDecisionService;
pub use doctor::{run_doctor, CheckStatus, DoctorCheck, DoctorReport, GAP_TARGET_VERSION};
pub use gateway::{
    build_omni_utility_gateway, build_omni_utility_http_router,
    build_omni_utility_http_router_from_state, default_local_ipc_socket, OmniUtilityBranchFactory,
};
pub use ngc_serve::{
    build_ngc_connector, build_ngc_connector_default, build_ngc_server_core, default_ngc_blob_dir,
    default_ngc_uds_socket, open_ngc_artifact_store, serve_ngc_stdio, NGC_MAX_FRAME_BYTES,
    NGC_VALID_MODULES,
};
#[cfg(unix)]
pub use ngc_serve::{serve_ngc_uds, serve_ngc_uds_with_ready};
