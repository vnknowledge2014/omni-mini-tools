# GraphProtocol integration & pin — v1.5.1

> **Superseded:** đã nâng cấp lên [GAP v2.0.1 (`21f113f`, `M21` Adaptive Engine + `M20 r7–r12` security hardening)](23-gap-v2.0.1.md). Tài liệu này được giữ lại làm hồ sơ lịch sử `M20`.

Cập nhật: 2026-12-20.

> Tài liệu trước đó: [GAP v1.5.0](21-gap-v1.5.0.md) (`735dd86`, milestone `M19`) · [GAP v1.4.1](20-gap-v1.4.1.md) (`01fd2e6`, milestone `M18`) · [GAP v1.4.0](19-gap-v1.4.0.md) (`78d355d`, milestone `M17`) · [GAP v1.3.0](07-gap-v1.3.0.md) (`ee23f7a`, milestone `M16`).

## 1. Trạng thái upstream & Workspace Pin

`../GraphProtocol` đang ở bản **GAP v1.5.1** (milestone `M20`):

| Trường | Giá trị |
|---|---|
| Commit (`HEAD`) | `8c0184230501114ad85e94da9d09fbdeb1f6d731` |
| Tag / `origin/main` | `v1.5.1` (`HEAD == origin/main`, 0 commit behind, working tree sạch) |
| Chuỗi commit chính M20 | `3095376` (`gap-core`/`gap-proto`/`gap-net`) → `13de0d9` (`gap-sec`/`gap-ngc-sdk`) → `53d441e` (`gap-s1` zero-`unsafe` + `route`/`index`/`models`) → `31e1540` (`ql`/`plan`/`exec`/`snapshot`/`balance`) → `111c22b` (CUA/OLAP/Code/CLI/Vector/SQL/Surreal) → `0827cd7` (macOS Seatbelt `(literal "/")` fix) → `61dab6d` (OpenAPI/GraphQL/gRPC/NDC/Peer/MCP/A2A/AG-UI) → `d1ee3d8` (`store`/`ingest`) → `c2a0ef7` (`transport`/`server`/`cli`/`conformance`) → `eba84b5` → `08ac554` → `8c01842` |
| Version nội bộ | `v1.5.1` (`CHANGELOG.md` milestone `M20`, hardening toàn bộ `40` crate) |
| Rust / Resolver | `resolver = "3"`, `rust-version = "1.98.1"` (`edition = "2021"` cho Omni Utility crates) |

## 2. Bản vá & năng lực bảo mật GAP v1.5.1 (`M20`)

| Hạng mục | Thành phần | Chi tiết |
|---|---|---|
| **Vá multi-row SDL/wire `computerListWindows` & `computerFindNodes`** | `gap-ngc-computer`, `crates/omni-utility-gap/tests/gateway_e2e.rs` | Bản `v1.5.1` đã sửa lỗi `v1.5.0` (trả `{ "windows": [...] }` lệch với `[ComputerWindow!]!`). `computerListWindows` và `computerFindNodes` nay trả đúng mảng dòng phẳng, key camelCase `AxNode`, và ẩn hoàn toàn giá trị nhạy cảm (`CUA-005` masking). Đã xác minh trực tiếp qua test `gap_v151_computer_list_windows_and_find_nodes_multirow_sdl_and_secret_masking` và bổ sung vào kiểm tra `CUA-014` `ResponseCache` exclusion. |
| **Zero `unsafe` toàn bộ workspace production GAP** | `gap-s1` (`mmap.rs`) | Loại bỏ ngoại lệ `unsafe` cuối cùng trong `gap-s1`, thay bằng `std::fs` có kiểm tra `symlink_metadata`, `O_NOFOLLOW`, và giới hạn đọc. 100% crate production GAP và 4 crate thư viện Omni Utility đều `#![forbid(unsafe_code)]`. |
| **Hardening bảo mật `M20`** | `gap-sec`, `gap-net`, `gap-ql`, `gap-store`, `gap-transport`, `gap-server` | `gap-approval-v2` (ràng buộc tenant/branch/TTL), chặn bypass IMDS trong `EgressGuard`, chặn GraphQL billion-laughs & `T2` `extend type`, sửa macOS Seatbelt `dyld` `SIGABRT`, ép quyền `0o700`/`0o600` cho SQLite trong `gap-store`, kiểm tra `snapshot.tenant_id` chéo tenant, và `GatewayAdmission` backpressure. |
| **Mở rộng `omni-utility doctor` (7 mục)** | `crates/omni-utility-gap/src/doctor.rs` | Bám sát `doctor_full.rs` của `v1.5.1`: `router.s1` trả `Fail` nếu cloud S1 provider (`gemini_decisions`, `jev_lts`, ...) dùng `http://`; thêm mục `transport.tls_and_storage` phát hiện cặp TLS cấu hình thiếu, `http3_listen` thiếu TLS, SQLite DB là symlink hoặc quyền lỏng hơn `0600`. |

## 3. Feature Matrix (`omni-utility-server`)

Giữ nguyên từ `v1.5.0`: `default = ["ipc", "cua"]`, `ipc`, `cua`, `http3`, `s1`, `federation-peer`, `adapters-all`, `full`.

## 4. Kiểm chứng (đã xác minh 2026-12-20)

| Gate | Kết quả |
|---|---|
| `./scripts/check_gap_version.sh` | `HEAD == origin/main == 8c0184230501114ad85e94da9d09fbdeb1f6d731` (`ok: GraphProtocol is at latest origin/main`) |
| `git -C ../GraphProtocol status -s` | Sạch (0 thay đổi) |
| `cargo fmt -p omni-utility-* -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings -A deprecated` | PASS (0 warnings; kiểm tra lại `omni-utility-gap` sau khi sửa `test_ctx()`) |
| `cargo check -p omni-utility-server --features s1` / `http3` / `full` | PASS cả 3 profile |
| `cargo test --workspace` | **138 passed; 0 failed; 0 ignored** (`omni-utility-agent` 21, `omni-utility-cli` 1+17, `omni-utility-core` 7, `omni-utility-gap` 12+14+3, `omni-utility-server` 1, `omni-utility-tools` 39+7+2+2+2+2+1+7) |
| `python3 scripts/check_plans.py` & `diff -q tools.json` | PASS (521 tool, 12 category; 2 bản `tools.json` đồng nhất) |
| Live smoke test (`thread_per_core`, 2 shards, `cua_computer` `T2`, `GAPB` v1 UDS) | `doctor` dev/prod **7/7 PASS**; `branch_count: 13`; `hub status` `gapb-v1`; `search --framing binary` (`word_counter` `1.0`); `decide` `NOUL` 2-key (`outputTokens: 0`, `yes: true`, `noul: 0.99`); `exec --batch` & `--pipelined` PASS; `SIGTERM` exit `0` |

Ghi chú kỹ thuật phát hiện & xử lý khi lên `v1.5.1`:
- `crates/omni-utility-gap/src/decide.rs`: `test_ctx()` được gán `snapshot.tenant_id = tenant.clone()` do `v1.5.1` (`M20`) kiểm tra bắt buộc `snapshot.tenant_id == principal.tenant` trong `RequestContext::try_new`.
- `crates/omni-utility-gap/tests/gateway_e2e.rs`: `gap_v151_computer_list_windows_and_find_nodes_multirow_sdl_and_secret_masking` xác nhận `computerListWindows` trả mảng `[ComputerWindow!]!` phẳng sạch không lỗi, `computerFindNodes` trả camelCase `[ComputerAxNode!]!`, và ẩn hoàn toàn giá trị nhạy cảm `s3cr3t-initial-value` (`CUA-005`).
