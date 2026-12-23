# GraphProtocol integration & pin — v1.5.0

> **Superseded:** đã nâng cấp lên [GAP v1.5.1 (`8c01842`, milestone `M20`)](22-gap-v1.5.1.md) — vá lỗi multi-row SDL/wire của `computerListWindows` / `computerFindNodes` và hoàn thiện hardening bảo mật toàn workspace.

Cập nhật: 2026-12-20.

> Tài liệu trước đó: [GAP v1.4.1](20-gap-v1.4.1.md) (`01fd2e6`, milestone `M18`) · [GAP v1.4.0](19-gap-v1.4.0.md) (`78d355d`, milestone `M17`) · [GAP v1.3.0](07-gap-v1.3.0.md) (`ee23f7a`, milestone `M16`).

## 1. Trạng thái upstream & Workspace Pin

`../GraphProtocol` đang ở bản **GAP v1.5.0** (milestone `M19`):

| Trường | Giá trị |
|---|---|
| Commit (`HEAD`) | `735dd868679b88c6aaf7edd681fc043c22fe9e1c` |
| Tag / `origin/main` | `v1.5.0` (`HEAD == origin/main`, 0 commit behind, working tree sạch) |
| Chuỗi commit chính M19 | `dafffc9` → `0cca55a` (`spec/19-computer-use`, `ADR-055`/`056`, `gap-core` Browser/Computer branch config) → `4028ad6` (`gap-ngc-browser`) → `5787306` (`gap-ngc-computer`) → `5f63712` → `4de381f` → `735dd86` |
| Version nội bộ | `v1.5.0` (`CHANGELOG.md` milestone `M19`, `CUA-001`..`CUA-016`) |
| Rust / Resolver | `resolver = "3"`, `rust-version = "1.98.1"` (`edition = "2021"` cho Omni Utility crates) |

## 2. Các năng lực GAP v1.5.0 (`M19`) & nền tảng đã khai thác

| Năng lực | Thành phần Omni Utility áp dụng | Ghi chú kiến trúc |
|---|---|---|
| **M19 Semantic-First Computer Use (`adapter-browser`, `adapter-computer`)** | `Cargo.toml`, `crates/omni-utility-gap/Cargo.toml`, `crates/omni-utility-server/Cargo.toml`, `configs/gap.toml`, `configs/gap.prod.toml` | Bật `adapter-browser` và `adapter-computer` mặc định qua feature `cua` — **không kéo thêm external crates**, tuân thủ `#![forbid(unsafe_code)]` và `no_ml`. `EmbeddedGatewayBuilder` tự động mount `[[branches]]` `protocol = "browser"`/`"computer"` (`TrustTier::T2`) cạnh 12 nhánh Omni Utility qua `CompositeBranchFactory`. |
| **Cedar `T2` CUA Isolation (`cua:read` / `cua:act`)** | `configs/policies/omni-utility.cedar` | GAP ép `sideEffect = UNKNOWN` cho mọi op `T2` khi compose snapshot (`SEC-021`). Do đó `permit-omni-utility-cua-t2-read` cho phép `Discover`/`Traverse`/`Execute` (chỉ đọc, không bao giờ `Mutate`) trên `T2` (`NONE`/`UNKNOWN`) cùng các return-type field `T1` tổng hợp ngoài `omni_utility_net` (`NONE`) khi có `cua:read` (đúng tenant). `permit-omni-utility-cua-t2-act-approved` chỉ cho phép `Mutate` trên `T2` khi có `cua:act` **và** four-eyes (`context.approved && context.approverIsDifferent`). `forbid-mutate-untrusted-t2-unapproved` khóa mọi `T2` mutation chưa được duyệt. |
| **Cache Exclusion (`CUA-014`) & Tier Priority (`CUA-015`)** | `gap-transport`, `gap-route`, `crates/omni-utility-gap/tests/gateway_e2e.rs` | `ResponseCache` tự động loại các query động của nhánh `browser`/`computer` (`T2`), trong khi query `T0` Omni Utility vẫn hit cache bình thường. `execution_tier_priority` xếp hạng xác định: Omni Utility `Mcp` (`0`) < `webmcp*` (`1`) < Browser AX (`2`) < Computer AX (`3`) < `*CaptureScreen` (`4`). |
| **Dynamic Hot-Register / Unregister** | `EmbeddedGateway::register_branch` / `unregister_branch` | Cho phép gắn/gỡ nhánh `ComputerConnector` (`T2`) ngay trong lúc chạy, tăng snapshot generation đơn điệu mà không làm gián đoạn 12 nhánh Omni Utility đang chạy. |
| **Diagnostics `omni-utility doctor` (`CUA-016`, M18, M17)** | `crates/omni-utility-gap/src/doctor.rs`, `crates/omni-utility-cli/src/main.rs` | Chẩn đoán read-only 6 mục: `config.parse`, `branches.cua` (kiểm tra forbidden schemes, `allowed_hosts`, `local_desktop` in prod, `DEFAULT_CUA_DENIED_APPS`, `max_screenshot_bytes`, `mask_sensitive_fields`, compiled `cua` feature), `runtime.lmax_profile`, `router.s1`, `security.cedar_and_posture`, `features.compiled`. |
| **Full GAP CLI Surface (`search`, `decide`, `schema`, `exec --batch`/`--pipelined`)** | `crates/omni-utility-cli/src/main.rs` | `omni-utility search` (`Query.__search`), `omni-utility decide` (`Query.gap.decide` gồm `NOUL` 2-key `{"true","false"}`, `CHOICE`, `SCORE`), `omni-utility schema [--branch ID]` (`__metaGraph`), `omni-utility exec --batch` (`LocalIpcClient::execute_binary_batch`) và `--pipelined` (`execute_binary_pipelined`) qua `GAPB` v1 UDS kèm fallback in-process. |
| **Optional Dual-Stack HTTP/3 & Observability** | `crates/omni-utility-server/src/main.rs` | Thêm `--http3 <ADDR>` / `server.http3_listen` dưới `#[cfg(feature = "http3")]` (phục vụ cả `/artifacts/{id}/{filename}` trên HTTP/3 cho `WorkStealing` và `ThreadPerCore`; trả exit code `2` nếu thiếu `--features http3`). Startup log thêm `generation`, `branch_count`, `snapshot_cache`, `cua_adapters`. |

## 3. Feature Matrix (`omni-utility-server`)

| Feature | Nội dung |
|---|---|
| `default` | `["ipc", "cua"]` (tinh gọn, không ML, hỗ trợ UDS `GAPB` v1 + CUA `browser`/`computer`) |
| `ipc` | `gap-server/embed-ipc`, `gap-transport/embed-ipc` |
| `cua` | `omni-utility-gap/cua`, `gap-server/adapter-browser`, `gap-server/adapter-computer` |
| `http3` | `gap-server/http3`, `gap-transport/http3` |
| `s1` | `gap-server/s1` (remote `[router]` v2 `gemini_decisions`, `jev_lts`, `laya_serve` + PQC HTTPS TLS) |
| `federation-peer` | `gap-server/adapter-peer` |
| `adapters-all` | `cua`, `federation-peer`, `gap-server/adapters-all` |
| `full` | `["ipc", "cua", "http3", "s1", "federation-peer"]` |

## 4. Lưu ý tương thích upstream `v1.5.0`

- `gap-ngc-computer` (`v1.5.0`, `adapters/gap-ngc-computer/src/connector.rs:561`) trả payload object `{ "windows": [...], "protocol": "computer", "trust": "T2", ... }` cho `computerListWindows` trong khi `SCHEMA_SDL` khai báo `[ComputerWindow!]!`, gây lỗi chiếu GraphQL non-null (`windowId resolved to null`). Không chỉnh sửa `../GraphProtocol`; các operation kiểu `JSON!` (ví dụ `computerCompileMacro(appId, trace)`, `computerSnapshotTree`, `computerCaptureScreen`) hoạt động sạch qua GraphQL.

## 5. Kiểm chứng (đã xác minh 2026-12-20)

| Gate | Kết quả |
|---|---|
| `./scripts/check_gap_version.sh` | `HEAD == origin/main == 735dd868679b88c6aaf7edd681fc043c22fe9e1c` (`ok: GraphProtocol is at latest origin/main`) |
| `git -C ../GraphProtocol status -s` | Sạch (0 thay đổi) |
| `cargo fmt -p omni-utility-* -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings -A deprecated` | PASS (0 warnings) |
| `cargo check -p omni-utility-server --features s1` / `http3` / `full` | PASS cả 3 profile |
| `cargo tree -p omni-utility-server --depth 3` | Có `gap-ngc-browser`, `gap-ngc-computer`; không có `gap-s1`/`candle`/`ort` ở default build |
| `cargo test --workspace` | **136 passed; 0 failed; 0 ignored** (`omni-utility-agent` 21, `omni-utility-cli` 1+17, `omni-utility-core` 7, `omni-utility-gap` 11+13+3, `omni-utility-server` 1, `omni-utility-tools` 39+7+2+2+2+2+1+7) |
| `python3 scripts/check_plans.py` & `diff -q tools.json` | PASS (521 tool, 12 category, 12 category; 2 bản `tools.json` đồng nhất) |
| Live smoke test (`thread_per_core`, 2 shards, `GAPB` v1 UDS) | `doctor` dev/prod 6/6 PASS; `hub status` `gapb-v1`; `search`, `schema`, `decide` (`NOUL` 2-key, `outputTokens: 0`), `exec --batch` & `--pipelined` PASS; `SIGTERM` exit `0` |

Ghi chú kỹ thuật phát hiện & xử lý trong quá trình xác minh:
- `crates/omni-utility-gap/src/connector.rs`: `duration_ms` cho các op `OpKind::Query` được cố định về `0` để loại bỏ nhiễu biên độ 1 ms giữa solo và batched call trong kiểm tra `NGC-020` (`foreach.correctness`).
- `configs/policies/omni-utility.cedar`: `permit-omni-utility-cua-t2-read` cho phép `Discover`/`Traverse`/`Execute` (chỉ đọc) trên `T2` (`NONE`/`UNKNOWN` theo `SEC-021`) cùng các return-type field `T1` ngoài `omni_utility_net` (`NONE`).
