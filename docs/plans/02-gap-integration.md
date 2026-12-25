# GAP integration (`../GraphProtocol` v2.0.1)

Cập nhật: 2026-12-23.

## 1. Quyết định kiến trúc

Không tự viết một “GAP-like” protocol và không còn dùng workaround `[[branches]]` HTTP giả + gRPC loopback nội bộ của v1.2.3. Hệ thống nhúng trực tiếp **`EmbeddedGateway`** (zero-spawn `InProcess<C>` qua `wrap_in_process_connector_with_redactor`) và dùng đầy đủ runtime **GAP v2.0.1 (`M21` Adaptive Engine + `M20 r7–r12` security hardening)**:

```text
omni-utility-server / omni-utility hub / omni-utility mcp --stdio / omni-utility exec
  ├─ ServerFile::load("configs/gap.toml")  (không còn [[branches]] giả)
  ├─ EmbeddedGatewayBuilder::from_server_file(...)
  │    ├─ 10 branch compute (TrustTier::T0): omni_utility_text .. omni_utility_business
  │    ├─ 1 branch meta     (TrustTier::T0): omni_utility_meta (5 meta-ops)
  │    ├─ 1 branch network  (TrustTier::T1): omni_utility_net (http_request)
  │    ├─ .with_a2a_text_agent(OmniUtilityA2aTextAgent)          (A2A v1.0 dual-mode)
  │    └─ .with_decision_service(OmniUtilityDecisionService)     (Query.gap.decide)
  ├─ TransportModeController (0/3..3/3 hot-toggle)
  │    ├─ local_ipc   (unix:// 0700/0600 + SO_PEERCRED / LOCAL_PEERCRED)
  │    ├─ offline_lan (lan+pqc:// X25519MLKEM768 + SAS/QR TOFU)
  │    └─ http_server (/graphql, /graphql/stream, /mcp, /a2a, /ag-ui, /artifacts/{id}/{filename}, /healthz, /readyz, /metrics)
  └─ gap_server::serve_stdio(gw.assembled()) (MCP stdio, log ra stderr)
```

Toàn bộ GraphQL validation, composition, Cedar policy, `ResponseCache`, `SnapshotCache`, `Query.gap.pipeline` / `Mutation.gap.runPipeline`, `Query.gap.decide`, `Query.__search`, MCP facade, A2A/AG-UI, W3C VC v2.0 receipts, và metrics đều dùng trực tiếp từ `gap-server` / `gap-transport` / `gap-ngc-sdk` (`default-features = false, features = ["embed-minimal", "embed-ipc"]`).

## 2. Cấu trúc trong repo

- `crates/omni-utility-tools/src/schemas.rs`: đặc tả `ToolInputSpec` (JSON Schema, enum, `example_input`, `key_summary`) cho toàn bộ 521 tool + 5 `omni_utility_*` meta-ops để agent black-box đọc được input hợp lệ mà không cần mã nguồn.
- `crates/omni-utility-gap/src/lib.rs`: `#![forbid(unsafe_code)]`, re-export đầy đủ `OmniUtilityConnector`, `OmniUtilityBranchConnector`, `OmniUtilityArtifactStore`, `serve_artifact`, `OmniUtilityA2aTextAgent`, `OmniUtilityDecisionService`, `approvals::{PendingApprovalItem, ApprovalDrainDecision, ApprovalDrainSummary, MAX_APPROVAL_ROUNDS, PENDING_APPROVALS_QUERY, decide_approval_mutation, extract_pending_approvals, drain_task_approvals}`, `build_omni_utility_gateway`, `build_omni_utility_http_router`, `build_omni_utility_http_router_from_state`, `default_local_ipc_socket`, `OmniUtilityBranchFactory`.
- `crates/omni-utility-gap/src/connector.rs`: `OmniUtilityBranchConnector` (12 sharded branches) + `OmniUtilityConnector` (gộp toàn bộ 521 tool + 5 meta-ops cho tương thích ngược); `describe()` xuất per-op `input_schema`, ví dụ `gapql` chạy được từ `schemas.rs`, SDL docstring trên mọi root field & type, `MetaSummary.node_categories`, và `annotations` quyền/approval (`omni-utility.{module,branch,trust,side_effect,requires_approval,approval_mode,required_scopes,input_keys,slug,category}`).
- `crates/omni-utility-gap/src/approvals.rs`: trích xuất & drain tuần tự **toàn bộ** `pendingApprovals` / `tasks.nodes[*].pendingApproval` / `pendingApproval` đơn lẻ (không cắt `.first()`, tối đa `MAX_APPROVAL_ROUNDS = 16`).
- `crates/omni-utility-gap/src/artifact_store.rs`: lưu blob content-addressed dưới `blob_dir`, tính **SHA-256 thật** (`sha2::Sha256`) + BLAKE3 blob ID, phục vụ `GET /artifacts/{id}/{filename}`.
- `crates/omni-utility-gap/src/a2a.rs`: `OmniUtilityA2aTextAgent` triển khai `gap_server::A2aTextAgentHandler`.
- `crates/omni-utility-gap/src/decide.rs`: `OmniUtilityDecisionService` triển khai `gap_core::decision::DecisionEvaluationService` cho `Query.gap.decide`.
- `crates/omni-utility-gap/src/gateway.rs`: `build_omni_utility_gateway`, `build_omni_utility_http_router`, `build_omni_utility_http_router_from_state` (factory `'static` cho `serve_thread_per_core`, dùng `gap_transport::router_without_fallback` + route `/artifacts/{id}/{filename}` tránh đụng fallback), `default_local_ipc_socket`, `OmniUtilityBranchFactory`.
- `crates/omni-utility-server/src/main.rs`: binary đa chế độ (`--config`, `--stdio`, `--local-ipc`, `--http`, `--no-http`, `--lan`, `--topology`, `--shards`, `--help`) hỗ trợ `WorkStealing` và `ThreadPerCore` (`SO_REUSEPORT`) + `ServeOptions` v1.4.0 (`tcp_nodelay`, `listen_backlog`, `shutdown_grace`).
- `crates/omni-utility-cli/src/main.rs`: `omni-utility exec` (hỗ trợ `--framing auto|json|binary` qua `GAPB` v1), `omni-utility mcp --stdio`, `omni-utility hub {start,status,stop}` (probe `GAPB` v1 + fallback NDJSON) với fallback in-process `EmbeddedGateway`.
- `configs/gap.toml` (dev), `configs/gap.prod.toml` (prod), `configs/policies/{schema.cedarschema,omni-utility.cedar}`.

## 3. `configs/gap.toml` & `configs/gap.prod.toml`

Không còn `[[branches]]` endpoint giả `http://127.0.0.1:1/graphql`. `GapConfig::validate()` kẹp `limits.max_request_body_bytes` trong `16_384..=16_777_216` (`16 MiB` — giá trị cũ `33554432` không hợp lệ; `configs/gap.toml` hiện đặt `4194304` = `4 MiB`).

```toml
profile = "dev"

[server]
listen = "127.0.0.1:37712"
shutdown_grace_ms = 5000

[server.runtime]
topology = "work_stealing" # prod template dùng "thread_per_core" (SO_REUSEPORT)
wait_strategy = "adaptive"
tcp_nodelay = true
listen_backlog = 1024

[gateway]
default_tenant = "omni-utility"
facade_spotlight = true

[gateway.response_cache]
enabled = true
max_entries = 10000
ttl_secs = 60
max_entry_bytes = 262144

[gateway.fast_path]
operation_cache_enabled = true
operation_cache_max_entries = 4096
pre_parse_response_cache = true

[exec.micro_batch]
enabled = false
window_us = 250
max_batch = 64
ring_capacity = 1024
wait_strategy = "adaptive"

[auth]
allow_anonymous = true   # chỉ dev; prod đặt false và dùng [[api_keys]]

[security]
policy_dir = "policies"
four_eyes_approval = true

[limits]
max_request_body_bytes = 4194304    # tối đa hợp lệ theo GapConfig::validate() là 16777216 (16 MiB; giá trị cũ 33554432 không hợp lệ)
max_response_body_bytes = 16777216
request_deadline_ms = 30000
max_pipeline_steps = 16
max_cost_units = 20000

[transport_modes.local_ipc]
enabled = false

[transport_modes.http_server]
enabled = true

[audit]
receipts_enabled = true
anchor_v2_enabled = true
```

- **Production (`configs/gap.prod.toml`)**: `profile = "prod"`, `auth.allow_anonymous = false`, `graphql_field_suggestions = false` (`GQL-063`), `graphql_disable_introspection = true` (`GQL-064`), `pqc_tls_mode = "hybrid_preferred"`, `four_eyes_approval = true`, `[limits.cluster_quota]`, `[[api_keys]]` hash BLAKE3, và `[security] policy_dir = "policies"`.
- **Cedar policies (`configs/policies/`)**:
  - `schema.cedarschema` mở rộng `Principal` với `transport_origin?: String, transport_uid?: Long, transport_fingerprint?: String` để kiểm tra provenance theo kênh vận chuyển (`OPS-056`).
  - `omni-utility.cedar`: cho phép `T0` `NONE` (`Discover`/`Execute`/`Traverse`) với cùng tenant + scope `read`; cho phép `T0` `REVERSIBLE` (`Mutate`/`SubmitTask`/`CancelTask`) khi có `mutate:run`, `transport_origin == "local_unix_socket"`, hoặc dev `anonymous` có `read`; **ẩn và chặn `omni_utility_net` (`T1`, `http_request`, `IRREVERSIBLE`) theo `INV-05`** (`forbid-omni-utility-net-discover-missing-scope` ẩn khỏi caller thiếu `omni-utility:net` / `admin:schema` / `admin:policy`), đồng thời bắt buộc `omni-utility:net` **và** `context.approved && context.approverIsDifferent` khi `Execute`/`Mutate`; cấm cross-tenant nếu thiếu `admin:impersonate`.
- **Peer federation (`[federation]`)**: `configs/gap.toml` và `configs/gap.prod.toml` khai báo `inbound_enabled = false`, `node_id = "omni-utility-gateway"` (để Agent Card và federation có định danh rõ ràng; khi bật federation từ xa, lưu ý upstream `ServerPeerBackend::describe()` của `gap-server` hiện chỉ chuyển tiếp nguyên văn `schema_sdl` chứ không giữ metadata JSON `OperationDescriptor`, vì vậy docstring SDL trong `schema_sdl` là bắt buộc).

## 4. Sharded Branches & Hợp đồng Connector

### 4.1. 12 Sharded Branches

| Branch | Trust | Số op | Nội dung |
|---|---|---|---|
| `omni_utility_text` | `T0` | 89 | Module `text` |
| `omni_utility_image` | `T0` | 107 | Module `image` |
| `omni_utility_pdf` | `T0` | 61 | Module `pdf` |
| `omni_utility_calc` | `T0` | 80 | Module `calc` |
| `omni_utility_dev` | `T0` | 65 | Module `dev` (trừ `http-request`) |
| `omni_utility_data` | `T0` | 39 | Module `data` |
| `omni_utility_design` | `T0` | 30 | Module `design` |
| `omni_utility_file` | `T0` | 25 | Module `file` |
| `omni_utility_media` | `T0` | 14 | Module `media` |
| `omni_utility_business` | `T0` | 10 | Module `business` |
| `omni_utility_meta` | `T0` | 5 | `omni_utility_search`, `omni_utility_describe`, `omni_utility_call`, `omni_utility_batch`, `omni_utility_task` |
| `omni_utility_net` | `T1` | 1 | `http_request` (cách ly egress mạng) |

Toàn bộ root GraphQL field (`word_counter`, `merge_pdf`, `qr_generator`, …) là duy nhất toàn cục nên không đổi tên khi shard; đồng thời mỗi branch có `synopsis_hint` chuyên biệt, bulkhead/timeout độc lập, invalidation `ResponseCache` cô lập, và policy Cedar riêng cho `omni_utility_net`.

### 4.2. Phân tách `Query` vs `Mutation`

| Nhóm tool | GraphQL Root / `OpKind` | `SideEffectHint` | `idempotent_hint` | `ResponseCache` |
|---|---|---|---|---|
| Compute thuần túy & deterministic (bao gồm 5 meta-ops trên `omni_utility_meta`) | `Query` (`OpKind::Query`) | `SE_NONE` (`1`) | `true` | Có (cache `T0` sạch) |
| Sinh ngẫu nhiên / RNG / keygen / phụ thuộc đồng hồ (`omni_utility_tools::is_nondeterministic_slug`) | `Mutation` (`OpKind::Mutation`) | `SE_NONE` (`1`, `dryRun: true`) | `true` (theo `idempotency_key`) | Không (bỏ qua mọi `Mutation`) |
| Network I/O (`http-request`, `omni_utility_net`) | `Mutation` (`OpKind::Mutation`) | `SE_IRREVERSIBLE` (`3`, `dryRun: true`) | `false` | Không (và qua `EgressGuard` + `gap-net`) |

SDL trên mỗi branch dùng scalar `JSON` tích hợp của GAP:
- `type OmniUtilityArtifact { filename: String!, mime: String!, bytes: Int!, url: String, base64: String, sha256: String! }`
- `type OmniUtilityResult { ok: Boolean!, slug: String!, result: JSON, artifacts: [OmniUtilityArtifact!]!, warnings: [String!]!, duration_ms: Int!, error: OmniUtilityError }`
- `cost_weight`: `2` cho standard/`omni_utility_meta`/nondeterministic, `5` cho `image`/`pdf`/`media`, `10` cho `omni_utility_net`.

### 4.3. `OperationDescriptor` (Schema, Examples, SDL Docstrings, Annotations) & Tìm kiếm

- `BoundedElementIndex` và `precompute_snapshot_embeddings` của GAP index `op.id.name()`, `branch.synopsis`, `op.sdl`, và các `op.examples[].intent` có `negative: false`. Vì vậy mọi tool đều nạp `examples` tiếng Việt có dấu + dạng bỏ dấu/ASCII + slug + category cùng lệnh `gapql` mẫu hợp lệ lấy từ `omni_utility_tools::schemas::input_spec` (không còn `input: {}` rỗng).
- `schema_sdl` mang docstring đơn dòng hợp lệ cho `OmniUtilityError`, `OmniUtilityArtifact`, `OmniUtilityResult` và từng field `Query`/`Mutation`, kèm nhãn trust/quyền/approval (`[T0 | Query | read-only]`, `[T0 | Mutation | non-deterministic | scope: mutate:run]`, `[T1 | IRREVERSIBLE | ApprovalGate: four-eyes | scope: omni-utility:net]`).
- `annotations` của mỗi `OperationDescriptor` gắn `omni-utility.{module,branch,trust,side_effect,requires_approval,approval_mode,required_scopes,input_keys,slug,category}`, đồng thời `spec_hash` BLAKE3 băm cả độ dài `input_schema` để cache ETag phản ánh thay đổi schema.
- **Lưu ý upstream `GraphProtocol`:**
  - `ServerPeerBackend::describe()` (`gap-server/src/runtime_m8/peer_inbound.rs:810-884`) hiện dùng `..Default::default()` khi dựng descriptor inbound nên bỏ qua `description`, `input_schema`, `output_schema`, `examples`, `annotations` JSON và chỉ giữ `schema_sdl` — do đó docstring nhúng trực tiếp vào `schema_sdl` đảm bảo agent qua mọi kênh (MCP `gap_describe`, `__type`, và Peer federation) đều đọc được schema/enum/approval.
  - `McpFacade` (`gap-server/src/assemble.rs:2233-2253`) hiện nhận `AllVisible` (dev) / `HideT2` (prod) thay vì Cedar `branch_visibility` (khác với `__metaGraph`, `__search`, `__schema`, Agent Card, A2A và AG-UI đã áp dụng `INV-05`), vì vậy MCP `gap_describe` vẫn hiển thị `http_request` kèm nhãn rõ `[T1 | IRREVERSIBLE | ApprovalGate: four-eyes | scope: omni-utility:net]` trong khi MCP `gap_mutate` vẫn bị Cedar chặn (`GAP_FORBIDDEN`).

### 4.4. `describe`, `query`, `mutate`, Artifacts & Cancellation

- **`describe`**: tính `spec_hash` bằng BLAKE3 trên toàn bộ `ToolMeta` đã chuẩn hoá (`slug`, `name`, `category`, `categories`, `description`, `engine`, `params`, `steps`, độ dài `input_schema`, `crate version`), cache bằng `OnceLock`. Nếu `request.known_spec_hash == desc.spec_hash`, trả `DescribeResponse { not_modified: true, description: None }` (`NGC-010`).
- **`query`**:
  - Dùng `gap_ngc_sdk::foreach::foreach` + `ForeachRun::into_bounded_query_stream(max_response_bytes)` + `prost_struct_to_json_map_strict` (`NGC-020`, `NGC-025`, `NGC-027`, `ADR-035`).
  - Khử trùng lặp `VariableSet` qua `CanonicalKey`, cô lập lỗi từng index thành `RowSetChunk { error: Some(...), last_for_index: true }`, tôn trọng `scope.cancel` / `scope.deadline`, và offload handler đồng bộ sang `tokio::task::spawn_blocking` để không block Tokio worker.
  - Từ chối `predicate` / `order_by` / `page` chưa hỗ trợ bằng `NgcErrorCode::Unimplemented` (`NGC-023`).
- **`mutate`**:
  - `dry_run = true`: kiểm tra `operation` tồn tại và validate input trước khi trả `MutationOutcome::OutcomeDryRun` (`NGC-031`).
  - `idempotency_key`: cache theo `(tenant_id, operation, idempotency_key)` + hash tham số; replay trả `was_replayed: true`, khác tham số trả `NgcErrorCode::Conflict` (`NGC-030`).
- **Artifacts & `/artifacts/{id}/{filename}`**:
  - Hợp nhất projection cho **cả `query()` và `mutate()`**: luôn trả `filename`, `mime`, `bytes`, **SHA-256 thật** (`sha2::Sha256`), `url` (`/artifacts/<blake3_id>/<filename>`), và `base64` khi `bytes.len() <= 256 KiB` hoặc `options.base64 == true` (trong hạn mức response còn lại).
  - `OmniUtilityArtifactStore` kiểm tra strict 64 hex ký tự cho `id` trên `GET /artifacts/{id}/{filename}`, trả `Content-Type`, `Content-Disposition: attachment`, `X-Content-Type-Options: nosniff`, `Cache-Control: private, immutable`.
  - GAP connector luôn chạy với `ExecuteOptions::default()` (`allow_fs: false`, `max_total_artifact_bytes = 64 MiB`).

## 5. Khả năng GAP v1.3.0 – v2.0.1 & CLI

- **Runtime Topology (`[server.runtime]`) & `ServeOptions` v1.4.0**: hỗ trợ `work_stealing` (mặc định dev) và `thread_per_core` (`SO_REUSEPORT`, mặc định prod template) với `tcp_nodelay`, `listen_backlog`, `wait_strategy = "adaptive"` (tự đồng bộ xuống audit ring của `gap-server`), và override CLI `--topology` / `--shards`.
- **Fast-Path (`[gateway.fast_path]`) & `[exec.micro_batch]`**: bật `OperationCache` + pre-parse `ResponseCache` trên read path thuần túy while vẫn cô lập Cedar và bỏ qua Mutation.
- **Pipelines (`Query.gap.pipeline` / `Mutation.gap.runPipeline`)**: thực thi DAG tĩnh với `StepBindingInput` (RFC 6901 JSON Pointer, `VALUE` / `FOREACH_ITEM`). Đồng thời `omni_utility_task` trong `omni-utility-agent`/`omni_utility_meta` cũng đã thực thi DAG có kiểm tra chu trình, giới hạn `MAX_TASK_STEPS = 16`, và binding `$prev` / `$step.<id>` / `$<id>`.
- **A2A v1.0 (`A2aTextAgentHandler`)**: `OmniUtilityA2aTextAgent` xử lý `{ data: { gapql } }` qua `TaskEngine`, các lệnh text black-box có cấu trúc (`search`/`tìm`/`tim`, `describe`/`mô tả`/`mo ta`, `run`/`chạy`/`chay <slug> <json>` hoặc `<slug> <json>`), và routing ngôn ngữ tự nhiên qua `omni-utility-agent` (kèm tùy chọn fallback LLM nhiều vòng khi bật `OMNI_UTILITY_A2A_LLM=1`, dùng `resolve_provider_chain` + `EmbeddedAgent`); luôn giữ `allow_fs: false`, chặn prompt injection, và trả `Ok(None)` cho `http-request` để không bao giờ vượt Cedar/four-eyes.
- **Multi-Approval (`approvals.rs`)**: `extract_pending_approvals` và `drain_task_approvals` gom **tất cả** `pendingApprovals`, `data.gap.tasks.nodes[*]`, và `pendingApproval` đơn lẻ trên mọi vòng `decideApproval` kế tiếp (tối đa `MAX_APPROVAL_ROUNDS = 16`), tránh rơi mất hộp thoại duyệt thứ 2+ trên pipeline nhiều bước `IRREVERSIBLE`.
- **System-1 Decision (`Query.gap.decide`), `[router]` v2 & Laya S1 (`gap-s1`)**: `OmniUtilityDecisionService` chấm điểm `CHOICE` / `SCORE` / `NOUL` (hỗ trợ cả `NOUL` không `criteria` lẫn `NOUL` 2 khoá `{"true","false"}` của `v1.4.1`, `outputTokens: 0`), dùng diacritic folding + calibrated softmax + `is_prompt_injection`. Feature `s1` (`omni-utility-gap/s1`, `gap-server/s1`) nay được biên dịch **mặc định** trên `omni-utility-server` và `omni-utility-cli` (`default = ["ipc", "cua", "federation-peer", "s1"]` / `["s1"]`). Khi `[router].provider` được cấu hình (`gemini_decisions`, `jev_lts`, `laya_serve`, PQC HTTPS TLS), `build_omni_utility_gateway` nhường quyền wiring cho `gap-server` (mặc định dev/prod giữ `provider = "disabled"`). Ở lớp agent/CLI, `LayaDecisionRouter` hỗ trợ `laya_serve`/`vega`, `receptron_laya`, `jev`, `jev_lts`, `gemini_decisions`, `gemini_decision_1`, và `laya_candle` offline qua `OMNI_UTILITY_S1_DECISION_PROVIDER` / `--laya-*`.
- **`ResponseCache` & `SnapshotCache`**: cache response Moka theo Cedar policy cho `Query` thuần túy và cache snapshot kiểm tra BLAKE3.
- **M19 Semantic-First Computer Use (`browser`, `computer`, `CUA-001`..`CUA-016`)**: `gap-server` bật `adapter-browser` và `adapter-computer` mặc định qua feature `cua` (zero extra crates, `no_ml`, `#![forbid(unsafe_code)]`). Khai báo `[[branches]]` `protocol = "browser"` hoặc `"computer"` trong `gap.toml` sẽ tự gắn thêm nhánh `TrustTier::T2` cạnh 12 nhánh Omni Utility; Cedar `configs/policies/omni-utility.cedar` phân tách chặt `cua:read` (`T2`, `NONE`) và `cua:act` (four-eyes `context.approved && context.approverIsDifferent`). `CUA-014` loại live CUA khỏi `ResponseCache`, `CUA-015` xếp Omni Utility `Mcp` (`0`) < `webmcp*` (`1`) < Browser AX (`2`) < Computer AX (`3`) < `*CaptureScreen` (`4`). Hỗ trợ hot-register/unregister qua `EmbeddedGateway::register_branch`/`unregister_branch`.
- **Optional Dual-Stack HTTP/3 (`--http3 <ADDR>` / `server.http3_listen`)**: `omni-utility-server` hỗ trợ `--features http3` (phục vụ cả `/artifacts/{id}/{filename}` trên HTTP/3 cho `WorkStealing` lẫn `ThreadPerCore`) và từ chối sạch (exit `2`) nếu cấu hình HTTP/3 mà thiếu `--features http3`.
- **Adaptive Hardware-Symbiotic Engine (`[engine]`, `M21`, `OPT-001`..`OPT-016`, `ADR-057`..`ADR-059`) & `M20 r7–r12` Hardening**: `configs/gap.toml` và `configs/gap.prod.toml` cấu hình tường minh `[engine]` (`bloom_semi_join`, `idempotency_shield`, `quantized_vector_mode`, `redactor_automaton`, `cedar_bitset_eval`, `slot_pool_ring`, `semi_join_selectivity_threshold`, `bloom_fpr`, `max_bloom_bytes`); `omni-utility-server` log `HardwareProfile` (`simd_tier`, `cache_line_bytes`, `recommended_hot_shards`) + cấu hình `[engine]` lúc khởi động; bản vá `v2.0.1` (`r7`–`r12`) chặn undefined/cyclic fragment bombs qua `/graphql`, `/ag-ui`, `/mcp`, chặn bypass `@skip`/`@include` polymorphic authz, siết `submitTask` & `explain` depth-4 variable bombs, và truyền `LimitsConfig` xuống MCP/AG-UI/A2A.
- **Declarative Local/IPC/SSH Peer Transports (`d39280a`, `FED-020`..`022`, `FED-025`, `FED-027`, `SEC-062`, `TM-08`)**: feature `federation-peer` (`gap-server/adapter-peer`, `0` crate ngoài mới) được bật mặc định trên `omni-utility-gap` và `omni-utility-server`, cho phép mount subgraph cục bộ qua `[[branches]]` `protocol = "peer"` (`transport = "unix" | "stdio" | "ssh"`) hoặc `[[federation.peers]]` thuần TOML (`T2` read-only mặc định, `<gap:untrusted>` spotlighting, zero bearer passthrough). Cedar `configs/policies/omni-utility.cedar` thêm `permit-omni-utility-peer-t2-read` yêu cầu scope `peer:read` (vẫn chặn mutation `T2` chưa qua four-eyes).
- **Inbound NGC Subgraph Modes (`ngc_serve.rs`, Mô hình B `stdio://` & Mô hình C `unix://`)**: cho phép một Supergraph cha (`gap-server`) mount trực tiếp `omni-utility` mà không cần mở HTTP server:
  - `omni-utility ngc --stdio [--module all|text|...|meta|net] [--blob-dir DIR]` (hoặc `omni-utility-server --ngc-stdio [--ngc-module MOD]`): dùng `gap_ngc_sdk::stdio::serve_stdio_with_shutdown` với runtime `current_thread` gọn nhẹ (`max_blocking_threads = 4`) phù hợp `SandboxLauncher` (`RLIMIT_NPROC = 16`), `NGC_MAX_FRAME_BYTES = 16 MiB`, và tự fallback thư mục artifact ghi được (`current_dir` ưu tiên trong sandbox).
  - `omni-utility ngc --uds [<SOCK>] [--module MOD] [--blob-dir DIR]` (hoặc `omni-utility-server --ngc-uds [<SOCK>] [--ngc-module MOD]`): dùng `gap_ngc_sdk::uds::serve_uds_with_listener` (`0700`/`0600` + `peer_cred()`, mặc định `$HOME/.omnienc/run/ngc.sock` tách khỏi `hub.sock`), in một dòng JSON `{"status":"running","protocol":"ngc-uds",...}` sau khi bind và xoá socket sạch khi thoát.
- **CLI**:
  - `omni-utility doctor [--config <path>] [--json]`: chẩn đoán read-only **10 mục** (`config.parse`, `branches.cua`, `branches.peers` kiểm socket UDS không symlink/đúng loại socket `FED-020`, `ExecAllowList` + SHA-256 `stdio://` `FED-021`/`SEC-062`, file `ssh://` không symlink `FED-022`, `runtime.lmax_profile`, `engine.adaptive` kèm `SplitBlockBloomFilter` self-test & `HardwareProfile`, `router.s1` từ chối cloud cleartext `http://`, `transport.tls_and_storage`, `security.cedar_and_posture`, `agent.providers`, `features.compiled` gồm `federation_peer=true`, `s1=true`).
  - `omni-utility providers [list|check] [--json]`: liệt kê 20 AI provider/gateway presets (cấu hình mẫu `configs/providers.example.toml`, chỉ kiểm cờ `configured` từ biến môi trường, không lộ secret) và in chuỗi fallback + cấu hình Laya S1 đang kích hoạt.
  - `omni-utility system1 decide --state <TEXT> --question <TEXT> --option <KEY=DESC> [--option ...] [--provider <P>] [--endpoint <URL>] [--model <M>]`: gọi trực tiếp `LayaDecisionRouter::evaluate_custom_question` (`laya_serve`/`vega`, `laya_candle` offline, `jev_lts`, `gemini_decisions`).
  - `omni-utility search <query> [--first N]`: gọi `Query.__search`.
  - `omni-utility decide --state <JSON|@FILE> --questions <JSON|@FILE>`: gọi `Query.gap.decide` (hỗ trợ `NOUL` 2-key `{"true","false"}`, `CHOICE`, `SCORE`).
  - `omni-utility schema [--branch ID]`: gọi `Query.__metaGraph` để kiểm kê generation và các nhánh.
  - `omni-utility describe <slug>`: trả JSON đầy đủ từ `omni_utility_agent::describe` (`input_schema`, `example_input`, `gapql_example`, `key_summary`, và `gap` branch/trust/side_effect/approval).
  - `omni-utility ask [--provider <PRESET|PROVIDER/MODEL>] [--model <M>] [--base-url <URL>] [--fallback <SPEC1,SPEC2>] [--laya-provider <P>] [--laya-url <URL>] [--laya-model <M>] [--max-turns <N>] [--out <DIR>] [--via-gap [--socket <path>] [--framing auto|json|binary] [--config <path>] [--no-daemon]] '<prompt>'`: chạy `EmbeddedAgent` + `resolve_provider_chain` + `System1` cục bộ (xuất artifact kể cả nhánh multi-turn LLM qua `write_artifacts` SEC-C3) hoặc qua GAP GraphQL/ApprovalGate (`--via-gap`, gom toàn bộ `pendingApprovals` bằng `run_llm_with_meta_executor`).
  - `omni-utility approvals list | decide --task ID --approval ID --decision APPROVE|DENY [--note TEXT] [--socket <path>] [--framing ...] [--config <path>] [--no-daemon]`: liệt kê toàn bộ task `INPUT_REQUIRED` và duyệt từng approval four-eyes.
  - `omni-utility mcp --stdio [--config <path>]`: chạy `gap_server::serve_stdio(gw.assembled())` với `init_tracing_with_redactor` ra `stderr`.
  - `omni-utility hub start | status | stop`: quản lý broker UDS (`local_ipc`, `hub.pid`, `Shutdown::os`); `hub status` probe `GAPB` v1 (fallback NDJSON) và trả trường `"framing"`.

Xem chi tiết pin & nâng cấp M17 tại [`19-gap-v1.4.0.md`](19-gap-v1.4.0.md), M18 tại [`20-gap-v1.4.1.md`](20-gap-v1.4.1.md), M19 tại [`21-gap-v1.5.0.md`](21-gap-v1.5.0.md), M20 tại [`22-gap-v1.5.1.md`](22-gap-v1.5.1.md), và M21 / `v2.0.1` tại [`23-gap-v2.0.1.md`](23-gap-v2.0.1.md).

## 6. Lỗi & Kiểm thử

### 6.1. Bảng ánh xạ lỗi (`map_err`)

| `ToolError.code` | `gap.ngc.v1.ErrorCode` |
|---|---|
| `INVALID_ARGUMENT` | `INVALID_ARGUMENT` |
| `NOT_FOUND` | `NOT_FOUND` |
| `UNSUPPORTED_FORMAT` / `UNSUPPORTED_CODEC` | `UNIMPLEMENTED` |
| `TOO_LARGE` / `LIMIT_EXCEEDED` | `RESOURCE_EXHAUSTED` |
| `NETWORK_DENIED` | `PERMISSION_DENIED` |
| `DECODE_ERROR` / `ENCODE_ERROR` / `INTERNAL` | `INTERNAL` |

Thông điệp lỗi được chuẩn hoá, cắt ngắn an toàn và đi qua `Arc<Redactor>` để không rò rỉ secret.

### 6.2. Test Gates

1. **NGC Conformance (`crates/omni-utility-gap/tests/ngc_conformance.rs`)**: chạy bộ **`gap-conformance` NGC kit** (13 kiểm tra qua `gap_ngc_sdk::testing::in_memory_grpc`) cho cả `OmniUtilityConnector` và `OmniUtilityBranchConnector`, khẳng định `report.compatible() == true`.
2. **Gateway E2E (`crates/omni-utility-gap/tests/gateway_e2e.rs`)**: compose 12 branch, `Query.__search` VI + bỏ dấu, `qr_generator` artifact (`base64`/`sha256`/`url` + `GET /artifacts/{id}/{filename}`), `foreach` + cô lập lỗi từng index, `Query.gap.pipeline` 2 bước RFC 6901, `Query.gap.decide`, `ResponseCache` vs `uuid_generator` Mutation, Cedar allow/deny (`word_counter` vs `http_request`), `allow_fs: false`, `mutate` idempotency replay/conflict + `dry_run`, và A2A dual-mode (`{gapql}` + `{text}`).
3. **CLI Integration (`crates/omni-utility-cli/tests/cli_integration.rs`)**: test `list`, `describe`, `run`, `batch`, `ask`, SEC-C3 path traversal, `--stdin` lỗi UTF-8, và `omni-utility exec --no-daemon`.
