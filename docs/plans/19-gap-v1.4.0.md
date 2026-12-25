# GraphProtocol integration & pin — v1.4.0 (Lịch sử)

Cập nhật: 2026-12-16.

> Đã nâng cấp lên **[GAP v1.4.1](20-gap-v1.4.1.md)** (`01fd2e687a6b912081cc81f910f57775747f1e11`, milestone `M18`). Tài liệu trước đó: [GAP v1.3.0](07-gap-v1.3.0.md) (`ee23f7a`, milestone `M16`).

## 1. Trạng thái upstream & Workspace Pin

`../GraphProtocol` đang ở bản **GAP v1.4.0** (milestone `M17`):

| Trường | Giá trị |
|---|---|
| Commit (`HEAD`) | `78d355d590612dccceb53da16dc08cb5422a0328` |
| Commit nền M17 | `9d64a96` (`feat(m17): GAP v1.4.0 LMAX Disruptor, GAPB v1 & Thread-per-Core runtime`) + `78d355d` (fix CI Rust `1.98.1` + clippy + RustSec) |
| Nhánh / `origin/main` | `feat/m17-v1.4-lmax-perf` (`HEAD == origin/main`, 0 commit behind, working tree sạch) |
| Version nội bộ | `v1.4.0` (`CHANGELOG.md` milestone `M17`) |
| Rust / Resolver | `resolver = "3"`, `rust-version = "1.98.1"` (`edition = "2021"` cho Omni Utility crates) |

## 2. Các năng lực GAP v1.4.0 (`M17`) đã áp dụng

Kế thừa trọn bộ 12 sharded branches + `EmbeddedGateway` + `InProcess<C>` + Cedar + `ResponseCache` từ `v1.3.0`, nâng cấp `v1.4.0` bổ sung:

| Năng lực M17 | Thành phần Omni Utility áp dụng | Ghi chú kiến trúc |
|---|---|---|
| **`[server.runtime]` (`RuntimeTopology`, `WaitStrategy`, `ServeOptions`)** | `configs/gap.toml`, `configs/gap.prod.toml`, `crates/omni-utility-server/src/main.rs` | Dev mặc định `work_stealing`; Prod template dùng `thread_per_core` (`SO_REUSEPORT`, `tcp_nodelay = true`, `listen_backlog = 4096`). Truyền `tcp_nodelay`, `listen_backlog`, `shutdown_grace` vào `ServeOptions`; CLI hỗ trợ `--topology <work_stealing\|thread_per_core>` và `--shards <N>` (`1..=1024`). |
| **Thread-per-Core `SO_REUSEPORT` HTTP router factory** | `crates/omni-utility-gap/src/gateway.rs`, `lib.rs`, `omni-utility-server/src/main.rs` | Export `build_omni_utility_http_router_from_state(Arc<AppState>, Arc<OmniUtilityArtifactStore>)` là closure `'static` cho `gap_transport::serve_thread_per_core` và dọn thread qua `tpc_handle.join_async()` khi nhận `CancellationToken` shutdown. |
| **`[gateway.fast_path]` (`OperationCache` + pre-parse `ResponseCache`)** | `configs/gap.toml`, `configs/gap.prod.toml`, `gap-server` / `gap-transport` | Bật `operation_cache_enabled = true` (`4096` dev / `16384` prod) và `pre_parse_response_cache = true`, giữ nguyên cô lập Cedar cho `omni_utility_net` và bỏ qua `Mutation` (`uuid_generator`). |
| **`[exec.micro_batch]`** | `configs/gap.toml`, `configs/gap.prod.toml` | Khai báo đầy đủ cấu hình (`enabled = false` mặc định để giữ độ trễ 0ms ở tải thấp, `window_us = 250`, `max_batch = 64`, `ring_capacity = 1024`, `wait_strategy = "adaptive"`). |
| **LMAX Disruptor Audit Sequencer** | Tự động qua `cfg.server.runtime.wait_strategy` trong `gap-server` | Cấu hình `blocking \| adaptive \| yield \| busy_spin` được `gap-server` đọc tự động tại `server.runtime.wait_strategy`. |
| **`GAPB` v1 binary Protobuf IPC framing + pipelining + batching** | `crates/omni-utility-cli/src/main.rs`, `omni-utility-gap/tests/gateway_e2e.rs` | `omni-utility exec --framing <auto\|json\|binary>` gọi `LocalIpcClient::execute_binary` khi chọn `binary` (mặc định `auto`/`json` dùng NDJSON tương thích ngược). `omni-utility hub status` probe `GAPB` v1 trước rồi mới mở kết nối mới fallback NDJSON và xuất thêm trường `"framing": "gapb-v1" \| "ndjson"`. |

## 3. Lệnh kiểm chứng

```bash
./scripts/check_gap_version.sh
git -C ../GraphProtocol status -s
cargo fmt -p omni-utility-core -p omni-utility-tools -p omni-utility-agent -p omni-utility-gap -p omni-utility-cli -p omni-utility-server -- --check
cargo clippy --workspace --all-targets -- -D warnings -A deprecated
cargo test --workspace
python3 scripts/check_plans.py
diff -q crates/omni-utility-core/data/tools.json docs/registry/tools.json
cargo tree -p omni-utility-server | grep gap-
```

> Lưu ý: Tuyệt đối không sửa `../GraphProtocol`, không chạy `cargo fmt --all`, và không chạy `scripts/gen_plans.py`.
