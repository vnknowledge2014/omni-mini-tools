//! Graph Agent Protocol (`GAP`) v2.0.1 integration for Omni Utility's 521 tools and 5 meta-ops.
#![forbid(unsafe_code)]

pub mod a2a;
pub mod approvals;
pub mod artifact_store;
pub mod connector;
pub mod decide;
pub mod doctor;
pub mod gateway;

pub use a2a::OmniUtilityA2aTextAgent;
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
