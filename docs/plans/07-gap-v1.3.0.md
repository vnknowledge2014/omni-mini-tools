# GraphProtocol integration & pin — v1.3.0 (Lịch sử)

Cập nhật: 2026-12-15.

> Đã nâng cấp lên **[GAP v1.4.0](19-gap-v1.4.0.md)** (`78d355d590612dccceb53da16dc08cb5422a0328`, milestone `M17`). Tài liệu này được giữ lại làm hồ sơ kiến trúc nền `M15–M16`.

## 1. Trạng thái upstream & Workspace Pin

`../GraphProtocol` đang ở đúng bản mới nhất:

| Trường | Giá trị |
|---|---|
| Commit (`HEAD`) | `ee23f7abe4aa6d026e690180c9274215b9f08be2` |
| Nhánh / Mô tả | `feat/m16-v1.3-multimode-scale` (`fix(web): polish home architectural hero, 2x2 subgrid bento, and dark mode`) |
| Version nội bộ | `v1.3.0` (`CHANGELOG.md` 2026-12-13, milestone `M16`) |
| `origin/main` | cùng commit (`HEAD == origin/main`, 0 commit behind) |
| Tag gần nhất | `v0.1.0-rc.1` (upstream không tag từng minor GAP) |
| Wire version | `gap/0.1` |
| Rust / Resolver upstream | `edition = "2024"`, `resolver = "3"`, `rust-version = "1.98.1"` |

> Lưu ý: nếu trên máy có worktree phụ `../GraphProtocol-main`, worktree đó dừng ở `f8d730a` (M12 / `v1.2.3`); toàn bộ build/check của Omni Utility dùng `../GraphProtocol` tại `ee23f7a`.

### Tinh gọn Cargo dependencies (`Cargo.toml`)

Root `Cargo.toml` nâng lên `resolver = "3"` và `rust-version = "1.98.1"`, đồng thời tắt `default-features` của `gap-server` / `gap-transport` để loại bỏ 11 adapter ngoài, Candle ML và QUIC khỏi build mặc định:

```toml
[workspace.dependencies.gap-core]
path = "../GraphProtocol/crates/gap-core"
[workspace.dependencies.gap-proto]
path = "../GraphProtocol/crates/gap-proto"
[workspace.dependencies.gap-sec]
path = "../GraphProtocol/crates/gap-sec"
[workspace.dependencies.gap-net]
path = "../GraphProtocol/crates/gap-net"
[workspace.dependencies.gap-ngc-sdk]
path = "../GraphProtocol/crates/gap-ngc-sdk"
[workspace.dependencies.gap-store]
path = "../GraphProtocol/crates/gap-store"
[workspace.dependencies.gap-models]
path = "../GraphProtocol/crates/gap-models"
[workspace.dependencies.gap-transport]
path = "../GraphProtocol/crates/gap-transport"
default-features = false
features = ["embed-ipc"]
[workspace.dependencies.gap-server]
path = "../GraphProtocol/crates/gap-server"
default-features = false
features = ["embed-minimal", "embed-ipc"]
[workspace.dependencies.gap-conformance]
path = "../GraphProtocol/crates/gap-conformance"
```

`omni-utility-server` expose thêm feature opt-in: `default = ["ipc"]`, `ipc`, `http3`, `s1`, `federation-peer`.

## 2. Inventory các năng lực GAP v1.1 – v1.3.0 đã áp dụng

Thay cho lớp bọc `OmniUtilityBranchFactory` + `[[branches]]` HTTP giả kiểu `v1.2.3`, Omni Utility (Infinite Agent Labs) áp dụng trọn bộ kiến trúc **GAP v1.3.0**:

| Milestone / Tính năng GAP | Thành phần Omni Utility áp dụng | Ghi chú kiến trúc |
|---|---|---|
| **M15–M16 `EmbeddedGateway` & `InProcess<C>`** | `omni-utility-gap/src/gateway.rs`, `omni-utility-server/src/main.rs`, `omni-utility-cli` | `EmbeddedGatewayBuilder::with_branch` + `wrap_in_process_connector_with_redactor`; không spawn gRPC loopback, không cần `[[branches]]` giả trong `configs/gap.toml`. |
| **Category-sharded branches (`12` branches)** | `omni-utility-gap/src/connector.rs` | 10 branch compute `T0` (`omni_utility_text..omni_utility_business`) + `omni_utility_meta` (`T0`, 5 meta-ops) + `omni_utility_net` (`T1`, `gui_yeu_cau_http`). Tên field GraphQL gốc giữ nguyên 100%. |
| **`Query` vs `Mutation` & `ResponseCache`** | `omni-utility-gap/src/connector.rs`, `configs/gap.toml` | Compute thuần là `Query` (`SE_NONE`, cache được bởi Moka `ResponseCache`); RNG/clock (`is_nondeterministic_slug`) là `Mutation` (`SE_NONE`, `dryRun: true`, không cache); network I/O (`gui_yeu_cau_http`) là `Mutation` (`SE_IRREVERSIBLE`). |
| **M8 `gap-ngc-sdk::foreach` & `spawn_blocking`** | `omni-utility-gap/src/connector.rs` | Thay vòng `foreach` thủ công: khử trùng lặp `CanonicalKey`, `into_bounded_query_stream`, `prost_struct_to_json_map_strict`, `CallScope` deadline/cancel, và `tokio::task::spawn_blocking`. |
| **Artifacts + Real SHA-256 + `/artifacts/{id}/{filename}`** | `omni-utility-gap/src/artifact_store.rs`, `gateway.rs` | Hợp nhất cho cả `query()` & `mutate()`; SHA-256 thật (`sha2::Sha256`), inline `base64` (`<= 256 KiB` hoặc `options.base64`), route HTTP qua `gw.routes_explicit()` không đụng fallback. |
| **Honest `describe()` & `mutate()` + Discovery `examples`** | `omni-utility-gap/src/connector.rs` | `known_spec_hash` + `spec_hash` trên toàn bộ `ToolMeta`; `dry_run` validate op + input; `idempotency_key` replay/conflict; nạp positive `Example { intent }` VI + bỏ dấu cho `BoundedElementIndex` & `[embeddings]`. |
| **M8–M10 `gap-sec` Egress + `gap-net`** | `omni-utility-tools/src/dev.rs` (`gui-yeu-cau-http`) | Thay `ureq` bằng `EgressGuard` + `HttpClient::send_blocking` (xóa bỏ hoàn toàn `allow_private`, chặn SSRF DNS/redirect/IPv6). |
| **M16 `TransportModeController` & `LocalIpcClient`** | `omni-utility-server`, `omni-utility-cli` | Hỗ trợ `local_ipc` (`unix://` `0700`/`0600` + `peer_cred`), `offline_lan` (`lan+pqc://`), `http_server`, `serve_stdio` MCP; `omni-utility exec` / `omni-utility mcp --stdio` / `omni-utility hub {start,status,stop}`. |
| **M14–M15 `A2aTextAgentHandler` & `Query.gap.decide`** | `omni-utility-gap/src/a2a.rs`, `decide.rs` | `OmniUtilityA2aTextAgent` xử lý `{text}` qua `omni-utility-agent`; `OmniUtilityDecisionService` phục vụ System-1 `Query.gap.decide` (`outputTokens: 0`). |
| **M13 `gap-models` & `SnapshotCache`** | `omni-utility-agent/src/system1.rs`, `omni-utility-gap` | `l2_normalize` & `MAX_HTTP_BATCH_SIZE` trong `System1`; `SnapshotCache` BLAKE3 warm-start trên gateway. |
| **M12 Anti-harvesting & Cedar (`configs/policies/`)** | `configs/gap.prod.toml`, `configs/policies/` | `prod` tắt `graphql_field_suggestions`, giới hạn introspection, cấm `allow_anonymous`, ép `four_eyes_approval`, và policy Cedar kiểm tra `transport_origin` + `omni_utility_net`. |

## 3. Kiểm tra

```bash
./scripts/check_gap_version.sh
cargo tree -p omni-utility-server | grep gap-
cargo test -p omni-utility-gap -p omni-utility-server
cargo test -p omni-utility-cli
cargo clippy --workspace --all-targets -- -D warnings -A deprecated
```

Kết quả kỳ vọng:
- `./scripts/check_gap_version.sh`: `HEAD == origin/main` (`ee23f7a`), không báo lỗi.
- `cargo tree -p omni-utility-server` không kéo các adapter `gap-ngc-{openapi,sql,grpc,graphql,cli,code,ndc,olap,surreal,vector,peer}`.
- `ngc_conformance` đạt **13/13** checks trên `gap-conformance` NGC kit (`report.compatible() == true`).
- `gateway_e2e` và `cli_integration` pass toàn bộ.

## 4. Ghi chú bảo toàn upstream

- **Tuyệt đối không sửa `../GraphProtocol`** dưới mọi hình thức (kể cả `cargo fmt --all` trước đây từng làm format nhầm upstream). Luôn chạy `cargo fmt` theo từng package Omni Utility: `cargo fmt -p omni-utility-core -p omni-utility-tools -p omni-utility-agent -p omni-utility-gap -p omni-utility-cli -p omni-utility-server`.
- Để tái lập pin chính xác trên máy mới: `git worktree add ../GraphProtocol-v1.3.0 ee23f7a`.
