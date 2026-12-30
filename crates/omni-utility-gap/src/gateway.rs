use std::path::PathBuf;
use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use gap_core::config::{BranchSpec as GapBranchSpec, RouterProviderConfig};
use gap_core::error::ErrorCode;
use gap_core::ids::BranchUid;
use gap_core::traits::BoxFuture;
use gap_server::assemble::{
    wrap_in_process_connector_with_redactor, AssembleError, BranchBuildError, BranchFactory,
    BranchRuntime, ServerFile,
};
use gap_server::{EmbeddedGateway, EmbeddedGatewayBuilder};

use crate::a2a::{OmniUtilityA2aTextAgent, OmniUtilityFleetRuntimeProvider};
use crate::artifact_store::{serve_artifact, OmniUtilityArtifactStore};
use crate::connector::{branch_specs, OmniUtilityBranchConnector, OmniUtilityConnector};
use crate::decide::OmniUtilityDecisionService;

/// Returns the default Unix domain socket path used for Omni Utility local IPC mode:
/// `$HOME/.omnienc/run/hub.sock`, falling back to `/tmp/omni-utility-hub.sock`.
pub fn default_local_ipc_socket() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home)
                .join(".omnienc")
                .join("run")
                .join("hub.sock");
        }
    }
    PathBuf::from("/tmp/omni-utility-hub.sock")
}

/// Builds Omni Utility's 12-branch embedded GAP v2.2.0 gateway with A2A dual-tier runtime profile,
/// [`OmniUtilityFleetRuntimeProvider`], A2A text routing, and `Query.gap.decide` evaluation wired
/// in-process.
///
/// Any additional `[[branches]]` declared in `server_file` (including `protocol = "browser"`,
/// `protocol = "computer"` CUA branches, and opt-in M22/M23 `protocol = "docs"`, `"lsp"`, and
/// `"media"` branches) are automatically assembled alongside Omni Utility's 12 in-process branches
/// via `EmbeddedGatewayBuilder`'s `CompositeBranchFactory`.
///
/// When `[a2a].runtime_profile = "lite"` (the default) or `[a2a.fleet_introspection].enabled = false`,
/// upstream `gap-server` keeps `/a2a/v1/fleet/runtime` disabled (`404`) and omits the
/// fleet-introspection extension URI from the public `AgentCard` (`PROF-001`, `PROF-005`).
///
/// When `[router].provider` is `"disabled"` (the default), installs the deterministic local
/// [`OmniUtilityDecisionService`] so `Query.gap.decide` works offline with zero generative tokens.
/// When `[router].provider` is explicitly configured (e.g. GAP v1.4.1 `gemini_decisions`,
/// `jev_lts`, or `laya_serve` with native `gap-net` PQC HTTPS TLS), leaves decision evaluation
/// to `gap-server`'s `[router]` wiring (or fail-closed `INV-17` degradation when `--features s1`
/// is disabled).
pub async fn build_omni_utility_gateway(
    server_file: ServerFile,
    artifact_store: Arc<OmniUtilityArtifactStore>,
) -> Result<EmbeddedGateway, AssembleError> {
    let router_disabled = server_file.config().router.provider == RouterProviderConfig::Disabled;
    let node_id = server_file.config().federation.node_id.clone();
    let a2a_profile = server_file.config().a2a.runtime_profile;
    let a2a_llm_enabled = std::env::var("OMNI_UTILITY_A2A_LLM").is_ok_and(|v| v.trim() == "1");
    let redactor = Arc::clone(server_file.secret_redactor());
    let mut builder = EmbeddedGatewayBuilder::from_server_file(server_file);

    for spec in branch_specs() {
        let connector = OmniUtilityBranchConnector::for_module(
            spec.module,
            Arc::clone(&artifact_store),
            Arc::clone(&redactor),
        )
        .map_err(|err| AssembleError::Composition {
            branch: spec.branch_id.to_owned(),
            code: ErrorCode::Internal,
            message: err.message,
        })?;
        builder = builder.with_branch(spec.branch_id, spec.trust, connector)?;
    }

    builder = builder
        .with_a2a_text_agent(Arc::new(OmniUtilityA2aTextAgent::new(Arc::clone(
            &artifact_store,
        ))))
        .with_a2a_fleet_provider(Arc::new(
            OmniUtilityFleetRuntimeProvider::new(node_id, a2a_profile, a2a_llm_enabled)
                .with_redactor(Arc::clone(&redactor)),
        ));
    if router_disabled {
        builder = builder.with_decision_service(Arc::new(OmniUtilityDecisionService::new()));
    }

    builder.build().await
}

/// Composes an explicit Omni Utility HTTP [`Router`] directly from a shared [`gap_transport::AppState`]
/// and [`OmniUtilityArtifactStore`], adding `GET /artifacts/{id}/{filename}` alongside GAP's `/graphql`,
/// `/mcp`, `/a2a`, and health endpoints. Suitable as a `'static` per-shard factory for GAP v1.4.0
/// `gap_transport::serve_thread_per_core` (`SO_REUSEPORT` Thread-per-Core runtime).
pub fn build_omni_utility_http_router_from_state(
    app_state: Arc<gap_transport::AppState>,
    artifact_store: Arc<OmniUtilityArtifactStore>,
) -> Router {
    let artifact_router = Router::new()
        .route("/artifacts/{id}/{filename}", get(serve_artifact))
        .with_state(artifact_store);
    gap_transport::router_without_fallback(app_state).merge(artifact_router)
}

/// Composes the HTTP router for a built [`EmbeddedGateway`], adding `GET /artifacts/{id}/{filename}`
/// backed by `artifact_store` alongside GAP's `/graphql`, `/mcp`, `/a2a`, and health endpoints.
pub fn build_omni_utility_http_router(
    gw: &EmbeddedGateway,
    artifact_store: Arc<OmniUtilityArtifactStore>,
) -> Router {
    build_omni_utility_http_router_from_state(Arc::clone(&gw.assembled().app_state), artifact_store)
}

/// In-process [`BranchFactory`] used by custom GAP assembly callers that mount branches from
/// `ServerFile` definitions (`omni-utility`, `omni_utility_text`, ..., `omni_utility_net`, `omni_utility_meta`).
#[derive(Debug, Clone)]
pub struct OmniUtilityBranchFactory {
    artifact_store: Arc<OmniUtilityArtifactStore>,
}

impl OmniUtilityBranchFactory {
    /// Creates a branch factory sharing `artifact_store`.
    pub fn new(artifact_store: Arc<OmniUtilityArtifactStore>) -> Self {
        Self { artifact_store }
    }
}

impl Default for OmniUtilityBranchFactory {
    fn default() -> Self {
        let dir = std::env::temp_dir().join("omni-utility-gap-artifacts");
        let store = OmniUtilityArtifactStore::new(&dir).unwrap_or_else(|_| {
            OmniUtilityArtifactStore::new(std::env::temp_dir()).expect("temp dir exists")
        });
        Self::new(Arc::new(store))
    }
}

impl BranchFactory for OmniUtilityBranchFactory {
    fn build_branch<'a>(
        &'a self,
        server_file: &'a ServerFile,
        _branch_index: usize,
        branch: &'a GapBranchSpec,
        _uid: BranchUid,
    ) -> BoxFuture<'a, Result<BranchRuntime, BranchBuildError>> {
        Box::pin(async move {
            let redactor = Arc::clone(server_file.secret_redactor());
            let id_str = branch.id.as_str();

            if let Some(module) = id_str.strip_prefix("omni_utility_") {
                if let Ok(sharded) = OmniUtilityBranchConnector::for_module(
                    module,
                    Arc::clone(&self.artifact_store),
                    Arc::clone(&redactor),
                ) {
                    return wrap_in_process_connector_with_redactor(&branch.id, sharded, &redactor)
                        .await;
                }
            }

            let mono = OmniUtilityConnector::with_store_and_redactor(
                Arc::clone(&self.artifact_store),
                Arc::clone(&redactor),
            );
            wrap_in_process_connector_with_redactor(&branch.id, mono, &redactor).await
        })
    }
}
