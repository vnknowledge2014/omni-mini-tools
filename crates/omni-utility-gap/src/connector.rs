use std::collections::{BTreeMap, HashMap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use deunicode::deunicode;
use futures_util::{stream, Stream};
use gap_core::error::{clamp_error_message, NgcErrorCode, NgcErrorInfo};
use gap_core::snapshot::TrustTier;
use gap_ngc_sdk::connector::{BoxStream, CallScope, Connector, NgcResult};
use gap_ngc_sdk::error::{json_map_to_prost_struct, prost_struct_to_json_map_strict};
use gap_ngc_sdk::foreach::{foreach, ForeachConfig, SlotRows};
use gap_proto::ngc::v1::query_response::Chunk;
use gap_proto::ngc::v1::{
    Capabilities, Complete, ConnectorDescription, DescribeRequest, DescribeResponse, Example,
    ExplainResponse, HealthRequest, HealthResponse, Limits, MetaSummary, MutateRequest,
    MutateResponse, MutationOutcome, OpKind, OperationDescriptor, PaginationKind, Protocol,
    QueryRequest, QueryResponse, RowSetChunk, ServingStatus, SideEffectHint, SketchRequest,
    SketchResponse,
};
use gap_proto::NGC_WIRE_VERSION;
use gap_sec::vault::Redactor;
use omni_utility_agent::{
    execute_meta_with_options, graphql_string_literal, is_prompt_injection, json_to_graphql_literal,
};
use omni_utility_core::{
    get as get_tool_meta, registry, ErrorCode, ExecuteOptions, ToolError, ToolMeta,
    DEFAULT_MAX_OUTPUT_BYTES, MAX_BATCH_SIZE,
};
use omni_utility_tools::schemas::{input_spec, meta_input_spec, ToolInputSpec};
use omni_utility_tools::{
    execute as execute_tool, is_network_slug, is_nondeterministic_slug, module_for_slug,
    slugs_for_module, MODULE_NAMES,
};
use prost_types::{ListValue, Struct, Value as ProstValue};
use serde_json::{json, Map, Value};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::artifact_store::{project_artifacts, OmniUtilityArtifactStore};

/// Maximum number of entries cached in the bounded mutation idempotency store.
const IDEMPOTENCY_MAX_ENTRIES: usize = 4_096;
/// TTL for mutation idempotency records.
const IDEMPOTENCY_TTL: Duration = Duration::from_secs(15 * 60);
/// Cost weight assigned to CPU/memory-heavy media/image/PDF operations.
const HEAVY_COST_WEIGHT: u32 = 5;
/// Cost weight assigned to standard operations.
const STANDARD_COST_WEIGHT: u32 = 2;
/// Cost weight assigned to external HTTP network requests.
const NETWORK_COST_WEIGHT: u32 = 10;
/// Prompt/input probe value accepted only when `ngc_test_slow_hook` is enabled by tests.
const SLOW_TEST_SENTINEL: &str = "__ngc_slow_probe__";

/// The 5 GAP/agent meta-operations exposed by the `omni_utility_meta` branch and `OmniUtilityConnector`.
pub const META_OPS: &[&str] = &[
    "omni_utility_search",
    "omni_utility_describe",
    "omni_utility_call",
    "omni_utility_batch",
    "omni_utility_task",
];

/// Metadata defining one of Omni Utility's 12 sharded GAP branches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BranchSpec {
    /// Module identifier (`"text"`, ..., `"meta"`, `"net"`).
    pub module: &'static str,
    /// GAP branch identifier (`"omni_utility_text"`, ..., `"omni_utility_meta"`, `"omni_utility_net"`).
    pub branch_id: &'static str,
    /// Trust tier (`T0` for local pure/nondeterministic tools, `T1` for `omni_utility_net`).
    pub trust: TrustTier,
    /// Concurrency limit (`Limits.max_in_flight`) tuned for this domain.
    pub max_in_flight: u32,
    /// Compact routing hint (`<= 90` bytes, `<= 24` tokens).
    pub synopsis_hint: &'static str,
}

/// Complete specification of the 12 sharded Omni Utility branches.
pub const SHARDED_BRANCHES: &[BranchSpec] = &[
    BranchSpec {
        module: "text",
        branch_id: "omni_utility_text",
        trust: TrustTier::T0,
        max_in_flight: 64,
        synopsis_hint: "Vietnamese and English text processing, case, regex, hashing, formatting",
    },
    BranchSpec {
        module: "image",
        branch_id: "omni_utility_image",
        trust: TrustTier::T0,
        max_in_flight: 8,
        synopsis_hint: "Raster and SVG image resize, crop, convert, filter, OCR, and QR tools",
    },
    BranchSpec {
        module: "pdf",
        branch_id: "omni_utility_pdf",
        trust: TrustTier::T0,
        max_in_flight: 8,
        synopsis_hint: "PDF merge, split, compress, watermark, sign, extract, and render tools",
    },
    BranchSpec {
        module: "calc",
        branch_id: "omni_utility_calc",
        trust: TrustTier::T0,
        max_in_flight: 64,
        synopsis_hint: "Finance, loan, tax, unit conversion, date, math, and stats calculators",
    },
    BranchSpec {
        module: "dev",
        branch_id: "omni_utility_dev",
        trust: TrustTier::T0,
        max_in_flight: 64,
        synopsis_hint: "JSON, JWT, regex, SQL, diff, UUID, CIDR, and developer encoding tools",
    },
    BranchSpec {
        module: "data",
        branch_id: "omni_utility_data",
        trust: TrustTier::T0,
        max_in_flight: 64,
        synopsis_hint: "CSV, JSON, XML, spreadsheet, table conversion, query, and generators",
    },
    BranchSpec {
        module: "design",
        branch_id: "omni_utility_design",
        trust: TrustTier::T0,
        max_in_flight: 64,
        synopsis_hint: "Color palette, contrast, gradient, CSS layout, typography, SVG design",
    },
    BranchSpec {
        module: "file",
        branch_id: "omni_utility_file",
        trust: TrustTier::T0,
        max_in_flight: 8,
        synopsis_hint: "ZIP archive, checksum, EXIF metadata, encoding, and file inspection tools",
    },
    BranchSpec {
        module: "media",
        branch_id: "omni_utility_media",
        trust: TrustTier::T0,
        max_in_flight: 4,
        synopsis_hint: "Audio waveform, trim, convert, spectrogram, and media metadata tools",
    },
    BranchSpec {
        module: "business",
        branch_id: "omni_utility_business",
        trust: TrustTier::T0,
        max_in_flight: 8,
        synopsis_hint: "Invoice, receipt, barcode, VietQR, payroll, and business document tools",
    },
    BranchSpec {
        module: "net",
        branch_id: "omni_utility_net",
        trust: TrustTier::T1,
        max_in_flight: 8,
        synopsis_hint: "External HTTP network request execution (irreversible side effect)",
    },
    BranchSpec {
        module: "meta",
        branch_id: "omni_utility_meta",
        trust: TrustTier::T0,
        max_in_flight: 64,
        synopsis_hint:
            "Omni Utility tool search, schema describe, single call, batch, and task ops",
    },
];

/// Returns all 12 sharded branch specifications.
pub fn branch_specs() -> &'static [BranchSpec] {
    SHARDED_BRANCHES
}

/// Converts a Omni Utility slug (`word-counter`) into a unique GraphQL root field identifier (`word_counter`).
pub fn slug_to_field(slug: &str) -> String {
    let candidate = slug.replace('-', "_");
    if is_graphql_reserved(&candidate) {
        format!("{candidate}_tool")
    } else {
        candidate
    }
}

/// Returns all 527 globally unique GraphQL root operation names exposed by Omni Utility.
pub fn operation_names() -> Vec<String> {
    let mut names: Vec<String> = registry()
        .values()
        .map(|m| slug_to_field(&m.slug))
        .collect();
    names.extend(META_OPS.iter().map(|s| (*s).to_string()));
    names.sort();
    names
}

fn is_graphql_reserved(ident: &str) -> bool {
    matches!(
        ident,
        "query"
            | "mutation"
            | "subscription"
            | "type"
            | "interface"
            | "union"
            | "enum"
            | "input"
            | "scalar"
            | "extend"
            | "schema"
            | "directive"
            | "implements"
            | "fragment"
            | "on"
            | "true"
            | "false"
            | "null"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpTarget {
    Tool(&'static str),
    Meta(&'static str),
}

#[derive(Debug, Clone)]
struct OpEntry {
    field_name: String,
    module: &'static str,
    target: OpTarget,
    kind: OpKind,
    side_effect_hint: SideEffectHint,
    idempotent_hint: bool,
    supports_dry_run: bool,
    cost_weight: u32,
}

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
struct IdempotencyKey {
    tenant_id: String,
    operation: String,
    key: String,
}

#[derive(Debug, Clone)]
struct CachedMutation {
    args_hash: [u8; 32],
    response: MutateResponse,
    inserted_at: Instant,
}

#[derive(Debug, Default)]
struct IdempotencyStore {
    entries: HashMap<IdempotencyKey, CachedMutation>,
    order: VecDeque<IdempotencyKey>,
}

impl IdempotencyStore {
    fn purge_expired(&mut self, now: Instant) {
        while let Some(front) = self.order.front() {
            let expired = self
                .entries
                .get(front)
                .is_none_or(|e| now.duration_since(e.inserted_at) >= IDEMPOTENCY_TTL);
            if expired {
                if let Some(k) = self.order.pop_front() {
                    self.entries.remove(&k);
                }
            } else {
                break;
            }
        }
    }

    fn lookup(
        &mut self,
        slot: &IdempotencyKey,
        args_hash: [u8; 32],
    ) -> Option<Result<MutateResponse, NgcErrorInfo>> {
        let now = Instant::now();
        self.purge_expired(now);
        let entry = self.entries.get(slot)?;
        if entry.args_hash == args_hash {
            let mut replay = entry.response.clone();
            replay.was_replayed = true;
            Some(Ok(replay))
        } else {
            Some(Err(NgcErrorInfo::new(
                NgcErrorCode::Conflict,
                "idempotency key reused with different arguments",
            )))
        }
    }

    fn insert(&mut self, slot: IdempotencyKey, args_hash: [u8; 32], response: MutateResponse) {
        let now = Instant::now();
        self.purge_expired(now);
        while self.entries.len() >= IDEMPOTENCY_MAX_ENTRIES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&oldest);
        }
        self.order.push_back(slot.clone());
        self.entries.insert(
            slot,
            CachedMutation {
                args_hash,
                response,
                inserted_at: now,
            },
        );
    }
}

#[derive(Debug)]
struct ConnectorInner {
    branch_id: String,
    ops: HashMap<String, OpEntry>,
    description: ConnectorDescription,
    artifact_store: Arc<OmniUtilityArtifactStore>,
    redactor: Arc<Redactor>,
    in_flight: Arc<Semaphore>,
    idempotency: Mutex<IdempotencyStore>,
    max_in_flight: u32,
    max_response_bytes: u64,
    ngc_test_slow_hook: bool,
    synopsis_hint: String,
    ordered_entries: Vec<OpEntry>,
}

/// Domain-sharded or all-in-one NGC connector for Omni Utility tools.
#[derive(Debug, Clone)]
pub struct OmniUtilityBranchConnector {
    inner: Arc<ConnectorInner>,
}

impl OmniUtilityBranchConnector {
    /// Builds a connector for one of Omni Utility's 12 sharded branches:
    /// `"text" | "image" | "pdf" | "calc" | "dev" | "data" | "design" | "file" | "media" | "business" | "net" | "meta"`.
    pub fn for_module(
        module: &str,
        artifact_store: Arc<OmniUtilityArtifactStore>,
        redactor: Arc<Redactor>,
    ) -> Result<Self, ToolError> {
        let spec = SHARDED_BRANCHES
            .iter()
            .find(|s| s.module == module)
            .ok_or_else(|| {
                ToolError::new(
                    ErrorCode::NotFound,
                    format!("branch module not found: `{module}`"),
                )
            })?;

        let entries = collect_entries_for_module(spec.module);
        Ok(Self::from_parts(
            spec.branch_id,
            spec.synopsis_hint,
            spec.max_in_flight,
            DEFAULT_MAX_OUTPUT_BYTES as u64,
            false,
            entries,
            artifact_store,
            redactor,
        ))
    }

    /// Builds an all-in-one connector carrying all 522 Omni Utility tools plus 5 meta-ops.
    pub fn all(artifact_store: Arc<OmniUtilityArtifactStore>, redactor: Arc<Redactor>) -> Self {
        let mut entries = Vec::with_capacity(527);
        for spec in SHARDED_BRANCHES {
            entries.extend(collect_entries_for_module(spec.module));
        }
        Self::from_parts(
            "omni-utility",
            "Omni Utility 522 utility tools and discovery meta-operations",
            64,
            DEFAULT_MAX_OUTPUT_BYTES as u64,
            false,
            entries,
            artifact_store,
            redactor,
        )
    }

    /// Returns a clone with a custom `limits.max_response_bytes` cap (useful in conformance tests)
    /// and updates `spec_hash` deterministically to keep `Describe` consistent.
    #[must_use]
    pub fn with_max_response_bytes(&self, max_response_bytes: u64) -> Self {
        Self::from_parts(
            &self.inner.branch_id,
            &self.inner.synopsis_hint,
            self.inner.max_in_flight,
            max_response_bytes,
            self.inner.ngc_test_slow_hook,
            self.inner.ordered_entries.clone(),
            Arc::clone(&self.inner.artifact_store),
            Arc::clone(&self.inner.redactor),
        )
    }

    /// Enables the `__ngc_slow_probe__` cancellation/deadline test hook for conformance tests.
    /// Always `false` in production connectors.
    #[doc(hidden)]
    #[must_use]
    pub fn with_ngc_test_slow_hook(&self, enabled: bool) -> Self {
        Self::from_parts(
            &self.inner.branch_id,
            &self.inner.synopsis_hint,
            self.inner.max_in_flight,
            self.inner.max_response_bytes,
            enabled,
            self.inner.ordered_entries.clone(),
            Arc::clone(&self.inner.artifact_store),
            Arc::clone(&self.inner.redactor),
        )
    }

    /// Returns the GAP branch ID of this connector (`"omni_utility_text"`, `"omni-utility"`, ...).
    pub fn branch_id(&self) -> &str {
        &self.inner.branch_id
    }

    /// Returns the cached `ConnectorDescription` advertised via NGC `Describe`.
    pub fn description(&self) -> &ConnectorDescription {
        &self.inner.description
    }

    #[allow(clippy::too_many_arguments)]
    fn from_parts(
        branch_id: &str,
        synopsis_hint: &str,
        max_in_flight: u32,
        max_response_bytes: u64,
        ngc_test_slow_hook: bool,
        mut entries: Vec<OpEntry>,
        artifact_store: Arc<OmniUtilityArtifactStore>,
        redactor: Arc<Redactor>,
    ) -> Self {
        entries.sort_by(|a, b| a.field_name.cmp(&b.field_name));
        let ops: HashMap<String, OpEntry> = entries
            .iter()
            .map(|e| (e.field_name.clone(), e.clone()))
            .collect();

        let output_schema = build_output_schema();
        let description = build_description(
            branch_id,
            synopsis_hint,
            max_in_flight,
            max_response_bytes,
            &entries,
            &output_schema,
        );

        Self {
            inner: Arc::new(ConnectorInner {
                branch_id: branch_id.to_string(),
                ops,
                description,
                artifact_store,
                redactor,
                in_flight: Arc::new(Semaphore::new(max_in_flight.max(1) as usize)),
                idempotency: Mutex::new(IdempotencyStore::default()),
                max_in_flight,
                max_response_bytes,
                ngc_test_slow_hook,
                synopsis_hint: synopsis_hint.to_string(),
                ordered_entries: entries,
            }),
        }
    }
}

/// Backwards-compatible monolithic connector exposing all 522 Omni Utility tools and 5 meta-ops.
#[derive(Debug, Clone)]
pub struct OmniUtilityConnector {
    inner: OmniUtilityBranchConnector,
}

impl Default for OmniUtilityConnector {
    fn default() -> Self {
        Self::new()
    }
}

impl OmniUtilityConnector {
    /// Creates a monolithic connector backed by a default local temp artifact store.
    pub fn new() -> Self {
        let store_dir = std::env::temp_dir().join("omni-utility-gap-artifacts");
        let store = OmniUtilityArtifactStore::new(&store_dir).unwrap_or_else(|_| {
            let fallback = std::env::temp_dir();
            OmniUtilityArtifactStore::new(fallback).expect("temp dir exists")
        });
        Self::with_store_and_redactor(Arc::new(store), Arc::new(Redactor::default()))
    }

    /// Creates a monolithic connector using an explicit artifact store and secret redactor.
    pub fn with_store_and_redactor(
        artifact_store: Arc<OmniUtilityArtifactStore>,
        redactor: Arc<Redactor>,
    ) -> Self {
        Self {
            inner: OmniUtilityBranchConnector::all(artifact_store, redactor),
        }
    }

    /// Returns a clone with a custom `limits.max_response_bytes` cap (used in conformance tests).
    #[must_use]
    pub fn with_max_response_bytes(&self, max_response_bytes: u64) -> Self {
        Self {
            inner: self.inner.with_max_response_bytes(max_response_bytes),
        }
    }

    /// Enables the `__ngc_slow_probe__` cancellation/deadline hook for conformance tests.
    #[doc(hidden)]
    #[must_use]
    pub fn with_ngc_test_slow_hook(&self, enabled: bool) -> Self {
        Self {
            inner: self.inner.with_ngc_test_slow_hook(enabled),
        }
    }

    /// Returns the inner [`OmniUtilityBranchConnector`].
    pub fn as_branch_connector(&self) -> &OmniUtilityBranchConnector {
        &self.inner
    }
}

impl Connector for OmniUtilityConnector {
    fn describe(
        &self,
        request: DescribeRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<DescribeResponse>> + Send {
        self.inner.describe(request, scope)
    }

    fn query(
        &self,
        request: QueryRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<BoxStream<QueryResponse>>> + Send {
        self.inner.query(request, scope)
    }

    fn mutate(
        &self,
        request: MutateRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<MutateResponse>> + Send {
        self.inner.mutate(request, scope)
    }

    fn sketch(
        &self,
        request: SketchRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<SketchResponse>> + Send {
        self.inner.sketch(request, scope)
    }

    fn health(
        &self,
        request: HealthRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<HealthResponse>> + Send {
        self.inner.health(request, scope)
    }

    fn explain(
        &self,
        request: QueryRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<ExplainResponse>> + Send {
        self.inner.explain(request, scope)
    }
}

impl Connector for OmniUtilityBranchConnector {
    fn describe(
        &self,
        request: DescribeRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<DescribeResponse>> + Send {
        let inner = Arc::clone(&self.inner);
        async move {
            check_scope(&scope)?;
            if !request.known_spec_hash.is_empty()
                && request.known_spec_hash == inner.description.spec_hash
            {
                return Ok(DescribeResponse {
                    not_modified: true,
                    description: None,
                });
            }
            Ok(DescribeResponse {
                not_modified: false,
                description: Some(inner.description.clone()),
            })
        }
    }

    fn query(
        &self,
        request: QueryRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<BoxStream<QueryResponse>>> + Send {
        let inner = Arc::clone(&self.inner);
        async move {
            check_scope(&scope)?;

            if request.predicate.is_some() {
                return Err(NgcErrorInfo::new(
                    NgcErrorCode::InvalidArgument,
                    "predicate pushdown is not supported",
                ));
            }
            if !request.order_by.is_empty() {
                return Err(NgcErrorInfo::new(
                    NgcErrorCode::Unimplemented,
                    "order_by pushdown is not supported",
                ));
            }
            if request.page.is_some() {
                return Err(NgcErrorInfo::new(
                    NgcErrorCode::Unimplemented,
                    "pagination is not supported",
                ));
            }

            let op = resolve_op(&inner, &request.operation)
                .cloned()
                .ok_or_else(|| {
                    NgcErrorInfo::new(
                        NgcErrorCode::NotFound,
                        format!("unknown operation `{}`", request.operation),
                    )
                })?;

            if op.kind != OpKind::Query {
                return Err(NgcErrorInfo::new(
                    NgcErrorCode::InvalidArgument,
                    format!(
                        "operation `{}` is a mutation and must be invoked via Mutate",
                        request.operation
                    ),
                ));
            }

            let base_args = parse_strict_args(request.arguments.as_ref())
                .map_err(|e| sanitize_ngc_error(e, &scope, &inner.redactor))?;

            let max_resp = inner.max_response_bytes;

            let permit = Arc::clone(&inner.in_flight)
                .try_acquire_owned()
                .map_err(|_| {
                    NgcErrorInfo::new(
                        NgcErrorCode::ResourceExhausted,
                        "connector in-flight capacity reached",
                    )
                })?;

            if request.foreach.is_empty() {
                if inner.ngc_test_slow_hook && contains_slow_sentinel(&base_args) {
                    let cancel_token = scope.cancel.clone();
                    let sleep = Box::pin(tokio::time::sleep_until(scope.deadline));
                    let cancel_fut = Box::pin(async move {
                        cancel_token.cancelled().await;
                    });
                    return Ok(Box::pin(SlowProbeStream {
                        scope,
                        permit: Some(permit),
                        sleep,
                        cancel_fut,
                        done: false,
                    }) as BoxStream<QueryResponse>);
                }

                let inner_exec = Arc::clone(&inner);
                let scope_exec = scope.clone();
                let mut handle = tokio::task::spawn_blocking(move || {
                    execute_entry_to_struct(&inner_exec, &op, &base_args, max_resp)
                });

                let row_res = tokio::select! {
                    biased;
                    () = scope.cancel.cancelled() => {
                        handle.abort();
                        return Err(NgcErrorInfo::new(NgcErrorCode::Cancelled, "request cancelled"));
                    }
                    () = tokio::time::sleep_until(scope.deadline) => {
                        handle.abort();
                        return Err(NgcErrorInfo::new(NgcErrorCode::DeadlineExceeded, "request deadline exceeded"));
                    }
                    joined = &mut handle => {
                        match joined {
                            Ok(r) => r,
                            Err(e) => Err(NgcErrorInfo::new(NgcErrorCode::Internal, format!("worker error: {e}"))),
                        }
                    }
                };

                drop(permit);
                let row =
                    row_res.map_err(|e| sanitize_ngc_error(e, &scope_exec, &inner.redactor))?;
                let row_bytes = prost_struct_wire_len(&row);
                let truncated = max_resp > 0 && row_bytes > max_resp;
                let rows = if truncated { Vec::new() } else { vec![row] };

                let items = vec![
                    Ok(QueryResponse {
                        chunk: Some(Chunk::Rows(RowSetChunk {
                            foreach_index: 0,
                            rows,
                            last_for_index: true,
                            error: None,
                        })),
                    }),
                    Ok(QueryResponse {
                        chunk: Some(Chunk::Complete(Complete {
                            truncated,
                            ..Complete::default()
                        })),
                    }),
                ];
                return Ok(Box::pin(stream::iter(items)) as BoxStream<QueryResponse>);
            }

            // `foreach` batch path through `gap_ngc_sdk::foreach` + `into_bounded_query_stream`.
            let cfg = ForeachConfig::new(MAX_BATCH_SIZE, inner.max_in_flight.max(1) as usize);
            let base_args_shared = Arc::new(base_args);
            let inner_batch = Arc::clone(&inner);
            let scope_batch = scope.clone();

            let run = foreach(
                request.foreach,
                cfg,
                &scope,
                move |distinct_inputs: Vec<Struct>| {
                    let base = Arc::clone(&base_args_shared);
                    let inner_exec = Arc::clone(&inner_batch);
                    let scope_inner = scope_batch.clone();
                    let cancel_watch = scope_batch.cancel.clone();
                    let deadline_watch = scope_batch.deadline;
                    let op_exec = op.clone();
                    async move {
                        check_scope(&scope_inner)?;

                        let mut parsed_sets = Vec::with_capacity(distinct_inputs.len());
                        for st in &distinct_inputs {
                            let parsed = prost_struct_to_json_map_strict(st)
                                .map(normalize_integral_map)
                                .map_err(|e| {
                                    sanitize_ngc_error(e, &scope_inner, &inner_exec.redactor)
                                });
                            parsed_sets.push(parsed);
                        }

                        let mut handle = tokio::task::spawn_blocking(move || {
                            let mut out = Vec::with_capacity(parsed_sets.len());
                            for parsed in parsed_sets {
                                if scope_inner.cancel.is_cancelled() {
                                    return Err(NgcErrorInfo::new(
                                        NgcErrorCode::Cancelled,
                                        "request cancelled",
                                    ));
                                }
                                if tokio::time::Instant::now() >= scope_inner.deadline {
                                    return Err(NgcErrorInfo::new(
                                        NgcErrorCode::DeadlineExceeded,
                                        "request deadline exceeded",
                                    ));
                                }
                                let item = match parsed {
                                    Ok(vs_map) => {
                                        let merged = merge_foreach_args(&base, &vs_map);
                                        match validate_input_options_shape(&merged) {
                                            Ok(()) => execute_entry_to_struct(
                                                &inner_exec,
                                                &op_exec,
                                                &merged,
                                                max_resp,
                                            ),
                                            Err(e) => Err(e),
                                        }
                                        .map(|row| SlotRows::new(vec![row]))
                                        .map_err(|e| {
                                            sanitize_ngc_error(
                                                e,
                                                &scope_inner,
                                                &inner_exec.redactor,
                                            )
                                        })
                                    }
                                    Err(e) => Err(e),
                                };
                                out.push(item);
                            }
                            Ok(out)
                        });

                        tokio::select! {
                            biased;
                            () = cancel_watch.cancelled() => {
                                handle.abort();
                                Err(NgcErrorInfo::new(NgcErrorCode::Cancelled, "request cancelled"))
                            }
                            () = tokio::time::sleep_until(deadline_watch) => {
                                handle.abort();
                                Err(NgcErrorInfo::new(NgcErrorCode::DeadlineExceeded, "request deadline exceeded"))
                            }
                            joined = &mut handle => {
                                match joined {
                                    Ok(r) => r,
                                    Err(e) => Err(NgcErrorInfo::new(NgcErrorCode::Internal, format!("worker error: {e}"))),
                                }
                            }
                        }
                    }
                },
            )
            .map_err(|e| sanitize_ngc_error(e, &scope, &inner.redactor))?;

            let bounded = run.into_bounded_query_stream(max_resp);
            Ok(Box::pin(PermitStream {
                inner: bounded,
                _permit: permit,
            }) as BoxStream<QueryResponse>)
        }
    }

    fn mutate(
        &self,
        request: MutateRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<MutateResponse>> + Send {
        let inner = Arc::clone(&self.inner);
        async move {
            check_scope(&scope)?;

            let op = resolve_op(&inner, &request.operation)
                .cloned()
                .ok_or_else(|| {
                    NgcErrorInfo::new(
                        NgcErrorCode::NotFound,
                        format!("unknown operation `{}`", request.operation),
                    )
                })?;

            if op.kind != OpKind::Mutation {
                return Err(NgcErrorInfo::new(
                    NgcErrorCode::InvalidArgument,
                    format!(
                        "operation `{}` is a query and must be invoked via Query",
                        request.operation
                    ),
                ));
            }

            let args_map = parse_strict_args(request.arguments.as_ref())
                .map_err(|e| sanitize_ngc_error(e, &scope, &inner.redactor))?;

            if request.dry_run {
                let target_slug = match op.target {
                    OpTarget::Tool(slug) | OpTarget::Meta(slug) => slug,
                };
                let (input_val, _, _) = extract_input_and_options(&args_map);
                let input_keys: Vec<Value> = input_val
                    .as_object()
                    .map(|m| m.keys().map(|k| json!(k)).collect())
                    .unwrap_or_default();
                let mut report = Map::new();
                report.insert("would_execute".to_string(), json!(target_slug));
                report.insert("operation".to_string(), json!(op.field_name));
                report.insert(
                    "side_effect".to_string(),
                    json!(side_effect_label(op.side_effect_hint)),
                );
                report.insert("input_keys".to_string(), Value::Array(input_keys));

                return Ok(MutateResponse {
                    outcome: MutationOutcome::OutcomeDryRun as i32,
                    dry_run_report: Some(json_map_to_prost_struct(&report)),
                    result: None,
                    was_replayed: false,
                    ..MutateResponse::default()
                });
            }

            let ctx = request.ctx.clone().unwrap_or_default();
            let args_hash = canonical_args_hash(&args_map);
            let slot = if ctx.idempotency_key.is_empty() {
                None
            } else {
                Some(IdempotencyKey {
                    tenant_id: ctx.tenant_id,
                    operation: op.field_name.clone(),
                    key: ctx.idempotency_key,
                })
            };

            if let Some(ref key_slot) = slot {
                let cached = {
                    let mut store = inner
                        .idempotency
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    store.lookup(key_slot, args_hash)
                };
                if let Some(res) = cached {
                    return res.map_err(|e| sanitize_ngc_error(e, &scope, &inner.redactor));
                }
            }

            let _permit = Arc::clone(&inner.in_flight)
                .try_acquire_owned()
                .map_err(|_| {
                    NgcErrorInfo::new(
                        NgcErrorCode::ResourceExhausted,
                        "connector in-flight capacity reached",
                    )
                })?;

            let inner_exec = Arc::clone(&inner);
            let scope_exec = scope.clone();
            let max_resp = inner.max_response_bytes;
            let mut handle = tokio::task::spawn_blocking(move || {
                execute_entry_to_struct(&inner_exec, &op, &args_map, max_resp)
            });

            let row_res = tokio::select! {
                biased;
                () = scope.cancel.cancelled() => {
                    handle.abort();
                    return Err(NgcErrorInfo::new(NgcErrorCode::Cancelled, "request cancelled"));
                }
                () = tokio::time::sleep_until(scope.deadline) => {
                    handle.abort();
                    return Err(NgcErrorInfo::new(NgcErrorCode::DeadlineExceeded, "request deadline exceeded"));
                }
                joined = &mut handle => {
                    match joined {
                        Ok(r) => r,
                        Err(e) => Err(NgcErrorInfo::new(NgcErrorCode::Internal, format!("worker error: {e}"))),
                    }
                }
            };

            let row = row_res.map_err(|e| sanitize_ngc_error(e, &scope_exec, &inner.redactor))?;
            let response = MutateResponse {
                result: Some(row),
                outcome: MutationOutcome::OutcomeApplied as i32,
                dry_run_report: None,
                was_replayed: false,
                ..MutateResponse::default()
            };

            if let Some(key_slot) = slot {
                let mut store = inner
                    .idempotency
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                store.insert(key_slot, args_hash, response.clone());
            }

            Ok(response)
        }
    }

    fn sketch(
        &self,
        request: SketchRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<SketchResponse>> + Send {
        let inner = Arc::clone(&self.inner);
        async move {
            check_scope(&scope)?;
            if resolve_op(&inner, &request.operation).is_none() {
                return Err(NgcErrorInfo::new(
                    NgcErrorCode::NotFound,
                    format!("unknown operation `{}`", request.operation),
                ));
            }
            Ok(SketchResponse {
                distinct_estimate: 1,
                null_ratio: 0.0,
                uniqueness_ratio: 1.0,
                bottom_k_hashes: Vec::new(),
                sample_count: 1,
                value_kind: "object".to_owned(),
                exact: true,
            })
        }
    }

    async fn health(
        &self,
        _request: HealthRequest,
        _scope: CallScope,
    ) -> NgcResult<HealthResponse> {
        Ok(HealthResponse {
            status: ServingStatus::Serving as i32,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            ..HealthResponse::default()
        })
    }

    fn explain(
        &self,
        request: QueryRequest,
        scope: CallScope,
    ) -> impl Future<Output = NgcResult<ExplainResponse>> + Send {
        let inner = Arc::clone(&self.inner);
        async move {
            check_scope(&scope)?;
            let op = resolve_op(&inner, &request.operation).ok_or_else(|| {
                NgcErrorInfo::new(
                    NgcErrorCode::NotFound,
                    format!("unknown operation `{}`", request.operation),
                )
            })?;
            let slug = match op.target {
                OpTarget::Tool(s) | OpTarget::Meta(s) => s,
            };
            let mut details = Map::new();
            details.insert("branch".to_string(), json!(inner.branch_id));
            details.insert("module".to_string(), json!(op.module));
            details.insert("slug".to_string(), json!(slug));
            details.insert("allow_fs".to_string(), json!(false));

            Ok(ExplainResponse {
                native_query: format!("omni-utility:{}:{slug}", op.module),
                details: Some(json_map_to_prost_struct(&details)),
            })
        }
    }
}

struct PermitStream {
    inner: BoxStream<QueryResponse>,
    _permit: OwnedSemaphorePermit,
}

impl Stream for PermitStream {
    type Item = NgcResult<QueryResponse>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.inner.as_mut().poll_next(cx)
    }
}

struct SlowProbeStream {
    scope: CallScope,
    permit: Option<OwnedSemaphorePermit>,
    sleep: Pin<Box<tokio::time::Sleep>>,
    cancel_fut: Pin<Box<dyn Future<Output = ()> + Send>>,
    done: bool,
}

impl Stream for SlowProbeStream {
    type Item = NgcResult<QueryResponse>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.done {
            return Poll::Ready(None);
        }
        if self.scope.cancel.is_cancelled() {
            self.done = true;
            self.permit.take();
            return Poll::Ready(Some(Err(NgcErrorInfo::new(
                NgcErrorCode::Cancelled,
                "request cancelled",
            ))));
        }
        let now = tokio::time::Instant::now();
        if now >= self.scope.deadline {
            self.done = true;
            self.permit.take();
            return Poll::Ready(Some(Err(NgcErrorInfo::new(
                NgcErrorCode::DeadlineExceeded,
                "request deadline exceeded",
            ))));
        }

        if self.sleep.as_mut().poll(cx).is_ready() {
            self.done = true;
            self.permit.take();
            return Poll::Ready(Some(Err(NgcErrorInfo::new(
                NgcErrorCode::DeadlineExceeded,
                "request deadline exceeded",
            ))));
        }
        if self.cancel_fut.as_mut().poll(cx).is_ready() {
            self.done = true;
            self.permit.take();
            return Poll::Ready(Some(Err(NgcErrorInfo::new(
                NgcErrorCode::Cancelled,
                "request cancelled",
            ))));
        }
        Poll::Pending
    }
}

fn resolve_op<'a>(inner: &'a ConnectorInner, raw: &str) -> Option<&'a OpEntry> {
    if let Some(entry) = inner.ops.get(raw) {
        return Some(entry);
    }
    if let Some(rest) = raw
        .strip_prefix(&inner.branch_id)
        .and_then(|s| s.strip_prefix('.'))
    {
        return inner.ops.get(rest);
    }
    None
}

fn check_scope(scope: &CallScope) -> NgcResult<()> {
    if scope.cancel.is_cancelled() {
        return Err(NgcErrorInfo::new(
            NgcErrorCode::Cancelled,
            "request cancelled",
        ));
    }
    if tokio::time::Instant::now() >= scope.deadline {
        return Err(NgcErrorInfo::new(
            NgcErrorCode::DeadlineExceeded,
            "request deadline exceeded",
        ));
    }
    Ok(())
}

fn collect_entries_for_module(module: &'static str) -> Vec<OpEntry> {
    match module {
        "meta" => META_OPS
            .iter()
            .map(|&name| OpEntry {
                field_name: name.to_string(),
                module: "meta",
                target: OpTarget::Meta(name),
                kind: OpKind::Query,
                side_effect_hint: SideEffectHint::SeNone,
                idempotent_hint: true,
                supports_dry_run: false,
                cost_weight: STANDARD_COST_WEIGHT,
            })
            .collect(),
        "net" => {
            let mut entries = Vec::new();
            for &m in MODULE_NAMES {
                for &slug in slugs_for_module(m) {
                    if is_network_slug(slug) {
                        entries.push(OpEntry {
                            field_name: slug_to_field(slug),
                            module: "net",
                            target: OpTarget::Tool(slug),
                            kind: OpKind::Mutation,
                            side_effect_hint: SideEffectHint::SeIrreversible,
                            idempotent_hint: false,
                            supports_dry_run: true,
                            cost_weight: NETWORK_COST_WEIGHT,
                        });
                    }
                }
            }
            entries
        }
        other => slugs_for_module(other)
            .iter()
            .copied()
            .filter(|slug| !is_network_slug(slug))
            .map(|slug| {
                if is_nondeterministic_slug(slug) {
                    OpEntry {
                        field_name: slug_to_field(slug),
                        module: other,
                        target: OpTarget::Tool(slug),
                        kind: OpKind::Mutation,
                        side_effect_hint: SideEffectHint::SeNone,
                        idempotent_hint: true,
                        supports_dry_run: true,
                        cost_weight: STANDARD_COST_WEIGHT,
                    }
                } else {
                    let cost_weight = if matches!(other, "image" | "pdf" | "media") {
                        HEAVY_COST_WEIGHT
                    } else {
                        STANDARD_COST_WEIGHT
                    };
                    OpEntry {
                        field_name: slug_to_field(slug),
                        module: other,
                        target: OpTarget::Tool(slug),
                        kind: OpKind::Query,
                        side_effect_hint: SideEffectHint::SeNone,
                        idempotent_hint: true,
                        supports_dry_run: false,
                        cost_weight,
                    }
                }
            })
            .collect(),
    }
}

fn build_operation_input_schema(spec: &ToolInputSpec) -> Struct {
    let mut props = Map::new();
    props.insert("input".to_string(), spec.schema.clone());
    props.insert(
        "options".to_string(),
        json!({
            "type": "object",
            "properties": {
                "base64": { "type": "boolean" },
                "locale": { "type": "string" },
                "now": { "type": "string" },
                "max_output_bytes": { "type": "integer" }
            },
            "additionalProperties": false
        }),
    );

    let mut root = Map::new();
    root.insert("type".to_string(), json!("object"));
    root.insert("properties".to_string(), Value::Object(props));
    root.insert("additionalProperties".to_string(), json!(true));
    json_map_to_prost_struct(&root)
}

fn spec_for_entry(entry: &OpEntry) -> ToolInputSpec {
    match entry.target {
        OpTarget::Tool(slug) => input_spec(slug),
        OpTarget::Meta(meta_op) => meta_input_spec(meta_op),
    }
}

fn build_output_schema() -> Struct {
    let mut props = Map::new();
    props.insert("ok".to_string(), json!({"type": "boolean"}));
    props.insert("slug".to_string(), json!({"type": "string"}));
    props.insert("result".to_string(), json!({}));
    props.insert("artifacts".to_string(), json!({"type": "array"}));
    props.insert("warnings".to_string(), json!({"type": "array"}));
    props.insert("duration_ms".to_string(), json!({"type": "integer"}));
    props.insert("error".to_string(), json!({"type": ["object", "null"]}));

    let mut root = Map::new();
    root.insert("type".to_string(), json!("object"));
    root.insert("properties".to_string(), Value::Object(props));
    json_map_to_prost_struct(&root)
}

fn build_description(
    branch_id: &str,
    synopsis_hint: &str,
    max_in_flight: u32,
    max_response_bytes: u64,
    entries: &[OpEntry],
    output_schema: &Struct,
) -> ConnectorDescription {
    let mut query_fields = String::new();
    let mut mutation_fields = String::new();
    let mut operations = Vec::with_capacity(entries.len());
    let mut node_categories = std::collections::BTreeSet::new();

    for entry in entries {
        let spec = spec_for_entry(entry);
        let (desc_text, examples, annotations) = describe_entry(branch_id, entry, &spec);
        if let Some(cat) = annotations.get("omni-utility.category") {
            node_categories.insert(cat.clone());
        }
        let op_input_schema = build_operation_input_schema(&spec);
        let se_sdl = match entry.side_effect_hint {
            SideEffectHint::SeIrreversible => {
                "@sideEffect(level: IRREVERSIBLE, idempotent: false, dryRun: true)"
            }
            _ => {
                if entry.kind == OpKind::Mutation {
                    "@sideEffect(level: NONE, idempotent: true, dryRun: true)"
                } else {
                    "@sideEffect(level: NONE, idempotent: true)"
                }
            }
        };
        let badge = if entry.side_effect_hint == SideEffectHint::SeIrreversible {
            "[T1 | IRREVERSIBLE | ApprovalGate: four-eyes | scope: omni-utility:net]"
        } else if entry.kind == OpKind::Mutation {
            "[T0 | Mutation | non-deterministic | scope: mutate:run]"
        } else {
            "[T0 | Query | read-only]"
        };
        let short_desc: String = if desc_text.chars().count() > 140 {
            format!("{}...", desc_text.chars().take(137).collect::<String>())
        } else {
            desc_text.clone()
        };
        let sdl_desc = graphql_string_literal(
            &format!("{badge} {short_desc} | input: {}", spec.key_summary),
            380,
        );
        let line = format!(
            "  {sdl_desc}\n  {}(input: JSON, options: JSON): OmniUtilityResult! {} @cost(weight: {})\n",
            entry.field_name, se_sdl, entry.cost_weight
        );
        match entry.kind {
            OpKind::Query => query_fields.push_str(&line),
            OpKind::Mutation => mutation_fields.push_str(&line),
            _ => {}
        }

        operations.push(OperationDescriptor {
            name: entry.field_name.clone(),
            kind: entry.kind as i32,
            description: desc_text,
            input_schema: Some(op_input_schema),
            output_schema: Some(output_schema.clone()),
            side_effect_hint: entry.side_effect_hint as i32,
            idempotent_hint: entry.idempotent_hint,
            supports_dry_run: entry.supports_dry_run,
            compensation_operation: String::new(),
            examples,
            cost_weight: entry.cost_weight,
            pagination: PaginationKind::PaginationNone as i32,
            key_fields: Vec::new(),
            annotations,
        });
    }

    let mut schema_sdl = String::from(
        "\"Structured error payload returned by an Omni Utility tool.\"\n\
         type OmniUtilityError {\n  code: String!\n  message: String!\n  field: String\n  hint: String\n}\n\n\
         \"Binary or file artifact generated by an Omni Utility tool (served at /artifacts/{id}/{filename}).\"\n\
         type OmniUtilityArtifact {\n  filename: String!\n  mime: String!\n  bytes: Int!\n  url: String\n  base64: String\n  sha256: String!\n}\n\n\
         \"Standard envelope returned by every Omni Utility GraphQL query or mutation.\"\n\
         type OmniUtilityResult {\n  ok: Boolean!\n  slug: String!\n  result: JSON\n  artifacts: [OmniUtilityArtifact!]!\n  warnings: [String!]!\n  duration_ms: Int!\n  error: OmniUtilityError\n}\n\n",
    );
    if !query_fields.is_empty() {
        schema_sdl.push_str("type Query {\n");
        schema_sdl.push_str(&query_fields);
        schema_sdl.push_str("}\n\n");
    }
    if !mutation_fields.is_empty() {
        schema_sdl.push_str("type Mutation {\n");
        schema_sdl.push_str(&mutation_fields);
        schema_sdl.push_str("}\n");
    }

    let has_queries = !query_fields.is_empty();
    let has_mutations = !mutation_fields.is_empty();
    let capabilities = Capabilities {
        foreach_batch: has_queries,
        predicate_ops: Vec::new(),
        order_by: false,
        pagination: PaginationKind::PaginationNone as i32,
        dry_run: has_mutations,
        idempotency: has_mutations,
        ..Capabilities::default()
    };
    let limits = Limits {
        max_batch_size: MAX_BATCH_SIZE as u32,
        max_in_flight: max_in_flight.max(1),
        max_page_size: 100,
        default_timeout_ms: 30_000,
        max_response_bytes,
    };

    let spec_hash = compute_spec_hash(
        branch_id,
        synopsis_hint,
        &schema_sdl,
        &capabilities,
        &limits,
        &operations,
    );

    ConnectorDescription {
        connector_id: branch_id.to_string(),
        connector_version: env!("CARGO_PKG_VERSION").to_string(),
        ngc_version: NGC_WIRE_VERSION.to_string(),
        protocol: Protocol::Custom as i32,
        spec_hash,
        capabilities: Some(capabilities),
        limits: Some(limits),
        schema_sdl,
        operations,
        meta: Some(MetaSummary {
            node_categories: node_categories.into_iter().collect(),
            edge_predicates: Vec::new(),
            synopsis_hint: synopsis_hint.to_string(),
        }),
        auth: None,
    }
}

fn describe_entry(
    branch_id: &str,
    entry: &OpEntry,
    spec: &ToolInputSpec,
) -> (String, Vec<Example>, HashMap<String, String>) {
    let kw = if entry.kind == OpKind::Mutation {
        "mutation"
    } else {
        "query"
    };
    let example_lit = json_to_graphql_literal(&spec.example_input);
    let snippet = format!(
        "{kw} {{ {}(input: {example_lit}) {{ ok result }} }}",
        entry.field_name
    );
    let is_net = entry.side_effect_hint == SideEffectHint::SeIrreversible;
    let trust = if is_net { "T1" } else { "T0" };
    let required_scopes = if is_net {
        "omni-utility:net"
    } else if entry.kind == OpKind::Mutation {
        "mutate:run"
    } else {
        "read|read:all"
    };

    let mut annotations = HashMap::new();
    annotations.insert("omni-utility.module".to_string(), entry.module.to_string());
    annotations.insert("omni-utility.branch".to_string(), branch_id.to_string());
    annotations.insert("omni-utility.trust".to_string(), trust.to_string());
    annotations.insert(
        "omni-utility.side_effect".to_string(),
        side_effect_label(entry.side_effect_hint).to_string(),
    );
    annotations.insert(
        "omni-utility.requires_approval".to_string(),
        if is_net { "true" } else { "false" }.to_string(),
    );
    if is_net {
        annotations.insert(
            "omni-utility.approval_mode".to_string(),
            "four_eyes".to_string(),
        );
    }
    annotations.insert(
        "omni-utility.required_scopes".to_string(),
        required_scopes.to_string(),
    );
    annotations.insert(
        "omni-utility.input_keys".to_string(),
        spec.input_keys.join(","),
    );

    match entry.target {
        OpTarget::Tool(slug) => {
            annotations.insert("omni-utility.slug".to_string(), slug.to_string());
            if let Some(meta) = get_tool_meta(slug) {
                annotations.insert("omni-utility.category".to_string(), meta.category.clone());
                let summary = truncate_chars(&meta.description, 140);
                let vi_desc = if summary.is_empty() {
                    meta.name.clone()
                } else {
                    format!("{} — {summary}", meta.name)
                };
                let folded_name = deunicode(&meta.name).to_lowercase();
                let folded_summary = deunicode(&summary).to_lowercase();
                let ex1 = Example {
                    intent: vi_desc.clone(),
                    negative: false,
                    gapql: snippet.clone(),
                };
                let ex2 = Example {
                    intent: format!("{folded_name} {slug} {} — {folded_summary}", meta.category),
                    negative: false,
                    gapql: snippet,
                };
                (vi_desc, vec![ex1, ex2], annotations)
            } else {
                let fallback = format!("Omni Utility tool `{slug}`");
                (
                    fallback.clone(),
                    vec![Example {
                        intent: fallback,
                        negative: false,
                        gapql: snippet,
                    }],
                    annotations,
                )
            }
        }
        OpTarget::Meta(meta_op) => {
            annotations.insert("omni-utility.slug".to_string(), meta_op.to_string());
            annotations.insert("omni-utility.category".to_string(), "meta".to_string());
            let (summary, en) = match meta_op {
                "omni_utility_search" => (
                    "Search Omni Utility tools by keyword or category",
                    "Search Omni Utility tools by English or ASCII-folded keywords",
                ),
                "omni_utility_describe" => (
                    "View detailed description, category, and parameters for an Omni Utility tool",
                    "Describe an Omni Utility tool's metadata, category, and parameters",
                ),
                "omni_utility_call" => (
                    "Call a single Omni Utility tool by slug inside the allow_fs=false sandbox",
                    "Call an Omni Utility tool by slug inside the allow_fs=false sandbox",
                ),
                "omni_utility_batch" => (
                    "Run up to 32 Omni Utility tools sequentially or combined in a batch",
                    "Execute up to 32 Omni Utility tools in a single batch",
                ),
                _ => (
                    "Validate and execute a multi-step plan across Omni Utility tools",
                    "Validate a multi-step task plan across Omni Utility tools",
                ),
            };
            (
                summary.to_string(),
                vec![
                    Example {
                        intent: summary.to_string(),
                        negative: false,
                        gapql: snippet.clone(),
                    },
                    Example {
                        intent: format!("{meta_op} — {en}"),
                        negative: false,
                        gapql: snippet,
                    },
                ],
                annotations,
            )
        }
    }
}

fn compute_spec_hash(
    branch_id: &str,
    synopsis_hint: &str,
    schema_sdl: &str,
    capabilities: &Capabilities,
    limits: &Limits,
    operations: &[OperationDescriptor],
) -> String {
    let mut h = blake3::Hasher::new();
    h.update(branch_id.as_bytes());
    h.update(b"\0");
    h.update(env!("CARGO_PKG_VERSION").as_bytes());
    h.update(b"\0");
    h.update(NGC_WIRE_VERSION.as_bytes());
    h.update(b"\0");
    h.update(synopsis_hint.as_bytes());
    h.update(b"\0");
    h.update(schema_sdl.as_bytes());
    h.update(b"\0");
    h.update(&[
        u8::from(capabilities.foreach_batch),
        u8::from(capabilities.order_by),
        u8::from(capabilities.dry_run),
        u8::from(capabilities.idempotency),
    ]);
    h.update(&capabilities.pagination.to_le_bytes());
    h.update(&limits.max_batch_size.to_le_bytes());
    h.update(&limits.max_in_flight.to_le_bytes());
    h.update(&limits.max_page_size.to_le_bytes());
    h.update(&limits.default_timeout_ms.to_le_bytes());
    h.update(&limits.max_response_bytes.to_le_bytes());
    for op in operations {
        h.update(op.name.as_bytes());
        h.update(&op.kind.to_le_bytes());
        h.update(&op.side_effect_hint.to_le_bytes());
        h.update(&[u8::from(op.idempotent_hint), u8::from(op.supports_dry_run)]);
        h.update(&op.cost_weight.to_le_bytes());
        h.update(op.description.as_bytes());
        if let Some(ref st) = op.input_schema {
            h.update(&prost_struct_wire_len(st).to_le_bytes());
        }
        for ex in &op.examples {
            h.update(ex.intent.as_bytes());
            h.update(ex.gapql.as_bytes());
        }
        let sorted_ann: BTreeMap<&str, &str> = op
            .annotations
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        for (k, v) in sorted_ann {
            h.update(k.as_bytes());
            h.update(v.as_bytes());
        }
    }
    h.finalize().to_hex().to_string()
}

fn parse_strict_args(raw: Option<&Struct>) -> NgcResult<Map<String, Value>> {
    let map = match raw {
        Some(st) => prost_struct_to_json_map_strict(st)?,
        None => Map::new(),
    };
    let normalized = normalize_integral_map(map);
    validate_input_options_shape(&normalized)?;
    Ok(normalized)
}

fn normalize_integral_map(map: Map<String, Value>) -> Map<String, Value> {
    map.into_iter()
        .map(|(k, v)| (k, normalize_integral_value(v)))
        .collect()
}

fn normalize_integral_value(val: Value) -> Value {
    match val {
        Value::Number(n) => {
            if n.is_u64() || n.is_i64() {
                Value::Number(n)
            } else if let Some(f) = n.as_f64() {
                if f.is_finite() && f.fract() == 0.0 {
                    if (0.0..=9_007_199_254_740_991.0).contains(&f) {
                        return json!(f as u64);
                    }
                    if (-9_007_199_254_740_991.0..0.0).contains(&f) {
                        return json!(f as i64);
                    }
                }
                Value::Number(n)
            } else {
                Value::Number(n)
            }
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(normalize_integral_value).collect()),
        Value::Object(map) => Value::Object(normalize_integral_map(map)),
        other => other,
    }
}

fn validate_input_options_shape(args: &Map<String, Value>) -> NgcResult<()> {
    if let Some(v) = args.get("input") {
        if !v.is_null() && !v.is_object() {
            return Err(NgcErrorInfo::new(
                NgcErrorCode::InvalidArgument,
                "`input` argument must be a JSON object",
            ));
        }
    }
    if let Some(v) = args.get("options") {
        if !v.is_null() && !v.is_object() {
            return Err(NgcErrorInfo::new(
                NgcErrorCode::InvalidArgument,
                "`options` argument must be a JSON object",
            ));
        }
    }
    Ok(())
}

/// Merges a `foreach` row's `VariableSet.values` into base `arguments`.
///
/// If base `arguments.input` is an object and `vs_map` does not specify `"input"`,
/// non-`"options"` variables merge into `arguments.input` rather than being shadowed
/// at the top level.
fn merge_foreach_args(
    base_args: &Map<String, Value>,
    vs_map: &Map<String, Value>,
) -> Map<String, Value> {
    let mut merged = base_args.clone();
    if vs_map.is_empty() {
        return merged;
    }

    if vs_map.contains_key("input") {
        for (k, v) in vs_map {
            if k == "input" {
                if let (Some(Value::Object(dst)), Value::Object(src)) = (merged.get_mut("input"), v)
                {
                    for (ik, iv) in src {
                        dst.insert(ik.clone(), iv.clone());
                    }
                    continue;
                }
            }
            merged.insert(k.clone(), v.clone());
        }
        return merged;
    }

    if let Some(Value::Object(dst_input)) = merged.get_mut("input") {
        let mut opt_override = None;
        for (k, v) in vs_map {
            if k == "options" {
                opt_override = Some(v.clone());
            } else {
                dst_input.insert(k.clone(), v.clone());
            }
        }
        if let Some(v) = opt_override {
            merged.insert("options".to_string(), v);
        }
    } else {
        for (k, v) in vs_map {
            merged.insert(k.clone(), v.clone());
        }
    }
    merged
}

fn extract_input_and_options(args: &Map<String, Value>) -> (Value, ExecuteOptions, Value) {
    let input_val = match args.get("input") {
        Some(Value::Null) => Value::Object(Map::new()),
        Some(v) => v.clone(),
        None => {
            let mut obj = Map::new();
            for (k, v) in args {
                if k != "options" {
                    obj.insert(k.clone(), v.clone());
                }
            }
            Value::Object(obj)
        }
    };

    let options_val = args.get("options").cloned().unwrap_or(Value::Null);
    let mut opts = ExecuteOptions::default();
    if let Some(obj) = options_val.as_object() {
        if let Some(b) = obj.get("base64").and_then(Value::as_bool) {
            opts.base64 = b;
        }
        if let Some(loc) = obj.get("locale").and_then(Value::as_str) {
            opts.locale = loc.to_string();
        }
        if let Some(max_out) = obj.get("max_output_bytes").and_then(Value::as_u64) {
            opts.max_output_bytes = (max_out as usize).min(DEFAULT_MAX_OUTPUT_BYTES);
        }
    }
    // Security invariant: GAP/remote requests MUST NEVER enable host filesystem access.
    opts.allow_fs = false;

    (input_val, opts, options_val)
}

fn execute_entry_to_struct(
    inner: &ConnectorInner,
    entry: &OpEntry,
    args: &Map<String, Value>,
    max_response_bytes: u64,
) -> NgcResult<Struct> {
    let started = Instant::now();
    let (input_val, opts, options_val) = extract_input_and_options(args);
    let duration_ms_for = || {
        if entry.kind == OpKind::Query {
            0_u64
        } else {
            started.elapsed().as_millis() as u64
        }
    };

    match entry.target {
        OpTarget::Tool(slug) => {
            let out = execute_tool(slug, &input_val, &opts).map_err(tool_error_to_ngc)?;
            let inline_cap = effective_inline_budget(max_response_bytes);
            let artifacts = project_artifacts(
                &out.artifacts,
                &inner.artifact_store,
                opts.base64,
                inline_cap,
            )
            .map_err(tool_error_to_ngc)?;

            let mut row = Map::new();
            row.insert("ok".to_string(), json!(true));
            row.insert("slug".to_string(), json!(slug));
            row.insert("result".to_string(), out.result);
            row.insert("artifacts".to_string(), Value::Array(artifacts));
            row.insert("warnings".to_string(), json!(out.warnings));
            row.insert("duration_ms".to_string(), json!(duration_ms_for()));
            row.insert("error".to_string(), Value::Null);
            Ok(json_map_to_prost_struct(&row))
        }
        OpTarget::Meta(meta_op) => {
            let result = execute_meta_safe(meta_op, &input_val, &options_val, &opts)
                .map_err(tool_error_to_ngc)?;
            let mut row = Map::new();
            row.insert("ok".to_string(), json!(true));
            row.insert("slug".to_string(), json!(meta_op));
            row.insert("result".to_string(), result);
            row.insert("artifacts".to_string(), Value::Array(Vec::new()));
            row.insert("warnings".to_string(), Value::Array(Vec::new()));
            row.insert("duration_ms".to_string(), json!(duration_ms_for()));
            row.insert("error".to_string(), Value::Null);
            Ok(json_map_to_prost_struct(&row))
        }
    }
}

fn execute_meta_safe(
    meta_op: &str,
    input_val: &Value,
    options_val: &Value,
    opts: &ExecuteOptions,
) -> Result<Value, ToolError> {
    if let Some(q) = input_val.get("query").and_then(Value::as_str) {
        if is_prompt_injection(q) {
            return Err(ToolError::new(
                ErrorCode::NetworkDenied,
                "query rejected due to prompt injection pattern",
            ));
        }
    }

    match meta_op {
        "omni_utility_search" => {
            let query = input_val.get("query").and_then(Value::as_str).unwrap_or("");
            let category = input_val.get("category").and_then(Value::as_str);
            let limit = input_val
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(10)
                .clamp(1, 50) as usize;
            let hits = omni_utility_core::search_tools(query, category, limit);
            let serialized: Vec<Value> = hits
                .into_iter()
                .map(|h| {
                    let _meta: Option<&ToolMeta> = get_tool_meta(&h.slug);
                    let is_net = is_network_slug(&h.slug);
                    let is_nondet = is_nondeterministic_slug(&h.slug);
                    let module = module_for_slug(&h.slug).unwrap_or("unknown");
                    let branch = if is_net {
                        "omni_utility_net".to_owned()
                    } else {
                        format!("omni_utility_{module}")
                    };
                    let spec = input_spec(&h.slug);
                    json!({
                        "slug": h.slug,
                        "field": slug_to_field(&h.slug),
                        "name": h.name,
                        "category": h.category,
                        "description": h.description,
                        "score": h.score,
                        "branch": branch,
                        "op_kind": if is_net || is_nondet { "MUTATION" } else { "QUERY" },
                        "requires_approval": is_net,
                        "key_summary": spec.key_summary,
                    })
                })
                .collect();
            Ok(json!({ "hits": serialized, "total": serialized.len() }))
        }
        "omni_utility_describe" => {
            let raw_slug = input_val
                .get("slug")
                .or_else(|| input_val.get("tool"))
                .and_then(Value::as_str)
                .ok_or_else(|| ToolError::field("slug", "missing tool slug"))?;
            let normalized = raw_slug.replace('_', "-");
            let lookup = if get_tool_meta(raw_slug).is_some() {
                raw_slug.to_string()
            } else {
                normalized
            };
            let mut val = omni_utility_agent::describe(&lookup)?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert("field".to_string(), json!(slug_to_field(&lookup)));
            }
            Ok(val)
        }
        "omni_utility_call" => {
            let slug = extract_meta_target_slug(input_val)?;
            if is_network_slug(&slug) {
                return Err(ToolError::new(
                    ErrorCode::NetworkDenied,
                    "http-request must be called directly via the http_request mutation so it passes Cedar review",
                ));
            }
            let forwarded = build_safe_meta_payload(input_val, options_val);
            execute_meta_with_options("omni_utility_call", &forwarded, opts)
        }
        "omni_utility_batch" => {
            if let Some(calls) = input_val.get("calls").and_then(Value::as_array) {
                ensure_no_network_slug_in_items(calls)?;
            }
            if let Some(steps) = input_val.get("steps").and_then(Value::as_array) {
                ensure_no_network_slug_in_items(steps)?;
            }
            let forwarded = build_safe_meta_payload(input_val, options_val);
            execute_meta_with_options("omni_utility_batch", &forwarded, opts)
        }
        "omni_utility_task" => {
            if let Some(steps) = input_val.get("steps").and_then(Value::as_array) {
                ensure_no_network_slug_in_items(steps)?;
            }
            let forwarded = build_safe_meta_payload(input_val, options_val);
            execute_meta_with_options("omni_utility_task", &forwarded, opts)
        }
        _ => {
            let forwarded = build_safe_meta_payload(input_val, options_val);
            execute_meta_with_options(meta_op, &forwarded, opts)
        }
    }
}

fn ensure_no_network_slug_in_items(items: &[Value]) -> Result<(), ToolError> {
    for item in items {
        if let Some(slug) = item
            .get("tool")
            .or_else(|| item.get("slug"))
            .and_then(Value::as_str)
            .map(str::trim)
        {
            let normalized = slug.replace('_', "-");
            if is_network_slug(slug) || is_network_slug(&normalized) {
                return Err(ToolError::new(
                    ErrorCode::NetworkDenied,
                    "http-request must be called directly via the http_request mutation so it passes Cedar review",
                ));
            }
        }
    }
    Ok(())
}

fn extract_meta_target_slug(input_val: &Value) -> Result<String, ToolError> {
    let raw = input_val
        .get("tool")
        .or_else(|| input_val.get("slug"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if get_tool_meta(raw).is_some() {
        Ok(raw.to_string())
    } else {
        Ok(raw.replace('_', "-"))
    }
}

fn build_safe_meta_payload(input_val: &Value, options_val: &Value) -> Value {
    let mut safe_args = input_val.as_object().cloned().unwrap_or_default();
    let mut safe_opts = options_val.as_object().cloned().unwrap_or_default();
    if let Some(nested) = safe_args.get("options").and_then(Value::as_object) {
        for (k, v) in nested {
            if k != "allow_fs" {
                safe_opts.insert(k.clone(), v.clone());
            }
        }
    }
    safe_opts.insert("allow_fs".to_string(), json!(false));
    safe_args.insert("options".to_string(), Value::Object(safe_opts));
    Value::Object(safe_args)
}

fn effective_inline_budget(max_response_bytes: u64) -> usize {
    if max_response_bytes == 0 {
        DEFAULT_MAX_OUTPUT_BYTES / 2
    } else {
        (max_response_bytes as usize).saturating_mul(3) / 4
    }
}

fn tool_error_to_ngc(err: ToolError) -> NgcErrorInfo {
    let code = match err.code {
        ErrorCode::InvalidArgument | ErrorCode::DecodeError => NgcErrorCode::InvalidArgument,
        ErrorCode::NotFound => NgcErrorCode::NotFound,
        ErrorCode::TooLarge | ErrorCode::LimitExceeded => NgcErrorCode::ResourceExhausted,
        ErrorCode::UnsupportedFormat | ErrorCode::UnsupportedCodec => NgcErrorCode::Unimplemented,
        ErrorCode::NetworkDenied => NgcErrorCode::PermissionDenied,
        ErrorCode::EncodeError | ErrorCode::Internal => NgcErrorCode::Internal,
    };
    NgcErrorInfo::new(code, err.message)
}

fn sanitize_ngc_error(err: NgcErrorInfo, scope: &CallScope, redactor: &Redactor) -> NgcErrorInfo {
    let mut scrubbed = scrub_text(err.message(), scope, redactor);
    if looks_like_backtrace(&scrubbed) {
        scrubbed = "operation failed due to internal error".to_string();
    }
    let clamped = clamp_error_message(scrubbed);
    let mut out = NgcErrorInfo::new(err.code, clamped);

    if let Some(details) = err.details {
        let mut clean_details = Map::new();
        for (k, v) in details {
            clean_details.insert(k, scrub_json_value(v, scope, redactor));
        }
        out = out.with_details(clean_details);
    }
    out
}

fn scrub_text(text: &str, scope: &CallScope, redactor: &Redactor) -> String {
    let mut out = redactor.redact_text(text);
    for (k, v) in &scope.metadata {
        let kl = k.to_ascii_lowercase();
        if !v.is_empty()
            && (kl.contains("auth")
                || kl.contains("token")
                || kl.contains("secret")
                || kl.contains("key")
                || kl.contains("cookie")
                || kl.contains("pass"))
        {
            out = out.replace(v, "***");
            if let Some(stripped) = v
                .strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
            {
                if !stripped.is_empty() {
                    out = out.replace(stripped, "***");
                }
            }
        }
    }
    out
}

fn scrub_json_value(val: Value, scope: &CallScope, redactor: &Redactor) -> Value {
    match val {
        Value::String(s) => Value::String(scrub_text(&s, scope, redactor)),
        Value::Array(arr) => Value::Array(
            arr.into_iter()
                .map(|x| scrub_json_value(x, scope, redactor))
                .collect(),
        ),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| (k, scrub_json_value(v, scope, redactor)))
                .collect(),
        ),
        other => other,
    }
}

fn looks_like_backtrace(s: &str) -> bool {
    [
        "stack backtrace",
        "panicked at",
        "RUST_BACKTRACE",
        "\n   at ",
    ]
    .iter()
    .any(|m| s.contains(m))
}

fn canonicalize_json(val: &Value) -> Value {
    match val {
        Value::Object(map) => {
            let sorted: BTreeMap<&String, Value> =
                map.iter().map(|(k, v)| (k, canonicalize_json(v))).collect();
            let mut out = Map::new();
            for (k, v) in sorted {
                out.insert(k.clone(), v);
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(canonicalize_json).collect()),
        other => other.clone(),
    }
}

fn canonical_args_hash(args: &Map<String, Value>) -> [u8; 32] {
    let canon = canonicalize_json(&Value::Object(args.clone()));
    let bytes = serde_json::to_vec(&canon).unwrap_or_default();
    *blake3::hash(&bytes).as_bytes()
}

fn contains_slow_sentinel(args: &Map<String, Value>) -> bool {
    if args.get("cidr").and_then(Value::as_str) == Some(SLOW_TEST_SENTINEL)
        || args.get("text").and_then(Value::as_str) == Some(SLOW_TEST_SENTINEL)
    {
        return true;
    }
    if let Some(input) = args.get("input").and_then(Value::as_object) {
        return input.get("cidr").and_then(Value::as_str) == Some(SLOW_TEST_SENTINEL)
            || input.get("text").and_then(Value::as_str) == Some(SLOW_TEST_SENTINEL);
    }
    false
}

fn side_effect_label(hint: SideEffectHint) -> &'static str {
    match hint {
        SideEffectHint::SeIrreversible => "IRREVERSIBLE",
        SideEffectHint::SeReversible => "REVERSIBLE",
        SideEffectHint::SeNone => "NONE",
        _ => "UNKNOWN",
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        out.push('…');
    }
    out
}

fn prost_struct_wire_len(st: &Struct) -> u64 {
    st.fields.iter().fold(0u64, |acc, (k, v)| {
        let entry_len = 2 + k.len() as u64 + 2 + prost_value_wire_len(v);
        acc + 2 + entry_len
    })
}

fn prost_value_wire_len(val: &ProstValue) -> u64 {
    match &val.kind {
        None | Some(prost_types::value::Kind::NullValue(_)) => 2,
        Some(prost_types::value::Kind::NumberValue(_)) => 9,
        Some(prost_types::value::Kind::BoolValue(_)) => 2,
        Some(prost_types::value::Kind::StringValue(s)) => 2 + s.len() as u64,
        Some(prost_types::value::Kind::StructValue(st)) => 4 + prost_struct_wire_len(st),
        Some(prost_types::value::Kind::ListValue(ListValue { values })) => values
            .iter()
            .fold(2u64, |acc, item| acc + 2 + prost_value_wire_len(item)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharded_branches_cover_all_527_operations_and_synopsis_budgets() {
        let mut total_ops = 0usize;
        let mut unique = std::collections::HashSet::new();

        for spec in branch_specs() {
            assert!(
                spec.synopsis_hint.len() <= 90,
                "{} synopsis too long: {} bytes",
                spec.branch_id,
                spec.synopsis_hint.len()
            );
            assert!(
                spec.synopsis_hint.split_whitespace().count() <= 24,
                "{} synopsis has too many tokens",
                spec.branch_id
            );

            let dir = tempfile::tempdir().unwrap();
            let store = Arc::new(OmniUtilityArtifactStore::new(dir.path()).unwrap());
            let redactor = Arc::new(Redactor::default());
            let conn =
                OmniUtilityBranchConnector::for_module(spec.module, store, redactor).unwrap();
            let desc = conn.description();
            assert_eq!(desc.connector_id, spec.branch_id);
            total_ops += desc.operations.len();
            for op in &desc.operations {
                assert!(
                    unique.insert(op.name.clone()),
                    "duplicate global root field {}",
                    op.name
                );
            }
        }
        assert_eq!(total_ops, 527);
        assert_eq!(unique.len(), 527);
    }

    #[test]
    fn foreach_merge_updates_nested_input_instead_of_being_shadowed() {
        let mut base = Map::new();
        base.insert("input".to_string(), json!({"text": "old", "trim": true}));
        let mut vs = Map::new();
        vs.insert("text".to_string(), json!("xin chao"));

        let merged = merge_foreach_args(&base, &vs);
        let (extracted, opts, _) = extract_input_and_options(&merged);
        assert_eq!(extracted["text"], json!("xin chao"));
        assert_eq!(extracted["trim"], json!(true));
        assert!(!opts.allow_fs);
    }

    #[test]
    fn describe_exposes_input_schemas_enums_examples_annotations_and_sdl_docs() {
        let mut checked = 0usize;
        for spec in branch_specs() {
            let dir = tempfile::tempdir().unwrap();
            let store = Arc::new(OmniUtilityArtifactStore::new(dir.path()).unwrap());
            let redactor = Arc::new(Redactor::default());
            let conn =
                OmniUtilityBranchConnector::for_module(spec.module, store, redactor).unwrap();
            let desc = conn.description();
            assert!(!desc.schema_sdl.is_empty());
            if spec.module != "meta" {
                assert!(
                    !desc
                        .meta
                        .as_ref()
                        .expect("meta summary")
                        .node_categories
                        .is_empty(),
                    "expected node_categories for {}",
                    spec.branch_id
                );
            }
            for op in &desc.operations {
                let schema_map = prost_struct_to_json_map_strict(
                    op.input_schema.as_ref().expect("op input_schema"),
                )
                .expect("valid input_schema");
                let input_props = schema_map["properties"]["input"]["properties"]
                    .as_object()
                    .expect("input properties map");
                assert!(
                    !input_props.is_empty(),
                    "empty input properties on {}",
                    op.name
                );
                assert!(
                    !op.examples.is_empty() && !op.examples[0].gapql.contains("input: {}"),
                    "expected concrete gapql example on {}: {:?}",
                    op.name,
                    op.examples
                );
                assert!(op.annotations.contains_key("omni-utility.trust"));
                assert!(op
                    .annotations
                    .contains_key("omni-utility.requires_approval"));
                assert!(op.annotations.contains_key("omni-utility.required_scopes"));
                assert!(op.annotations.contains_key("omni-utility.input_keys"));
                assert!(
                    desc.schema_sdl.contains(&format!("{} (", op.name))
                        || desc.schema_sdl.contains(&format!("{}(input:", op.name)),
                    "missing op in SDL: {}",
                    op.name
                );
                checked += 1;
            }
            if spec.branch_id == "omni_utility_net" {
                assert!(desc
                    .schema_sdl
                    .contains("ApprovalGate: four-eyes | scope: omni-utility:net"));
                let http_op = desc
                    .operations
                    .iter()
                    .find(|o| o.name == "http_request")
                    .expect("http_request op");
                assert_eq!(
                    http_op
                        .annotations
                        .get("omni-utility.requires_approval")
                        .map(String::as_str),
                    Some("true")
                );
                assert_eq!(
                    http_op
                        .annotations
                        .get("omni-utility.approval_mode")
                        .map(String::as_str),
                    Some("four_eyes")
                );
                assert_eq!(
                    http_op
                        .annotations
                        .get("omni-utility.required_scopes")
                        .map(String::as_str),
                    Some("omni-utility:net")
                );
                let schema_map =
                    prost_struct_to_json_map_strict(http_op.input_schema.as_ref().unwrap())
                        .unwrap();
                let methods = schema_map["properties"]["input"]["properties"]["method"]["enum"]
                    .as_array()
                    .expect("HTTP method enum");
                assert!(methods.contains(&json!("GET")) && methods.contains(&json!("POST")));
            }
        }
        assert_eq!(checked, 527);
    }

    #[test]
    fn meta_ops_block_network_slug_in_call_trim_batch_calls_and_task_steps() {
        let opts = ExecuteOptions::default();
        let err_call = execute_meta_safe(
            "omni_utility_call",
            &json!({"slug": " http-request ", "input": {"url": "https://example.com"}}),
            &json!({}),
            &opts,
        )
        .expect_err("trimmed http-request in omni_utility_call must be denied");
        assert_eq!(err_call.code, ErrorCode::NetworkDenied);

        let err_batch = execute_meta_safe(
            "omni_utility_batch",
            &json!({"calls": [{"slug": "http_request", "input": {"url": "https://example.com"}}]}),
            &json!({}),
            &opts,
        )
        .expect_err("http_request in omni_utility_batch.calls must be denied");
        assert_eq!(err_batch.code, ErrorCode::NetworkDenied);

        let err_task = execute_meta_safe(
            "omni_utility_task",
            &json!({"steps": [{"id": "s1", "slug": " http-request ", "input": {"url": "https://example.com"}}]}),
            &json!({}),
            &opts,
        )
        .expect_err("http-request in omni_utility_task.steps must be denied");
        assert_eq!(err_task.code, ErrorCode::NetworkDenied);
    }
}
