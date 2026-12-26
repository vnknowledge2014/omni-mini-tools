# GraphProtocol integration & pin — v2.0.1 (`d39280a`)

Cập nhật: 2026-12-26 (toàn bộ catalog/CLI/server/lỗi công cụ tiếng Anh + selftest 522/522 PASS trên nền GAP v2.0.1 `d39280a`).

> Tài liệu trước đó: [GAP v1.5.1](22-gap-v1.5.1.md) (`8c01842`, milestone `M20`) · [GAP v1.5.0](21-gap-v1.5.0.md) (`735dd86`, milestone `M19`) · [GAP v1.4.1](20-gap-v1.4.1.md) (`01fd2e6`, milestone `M18`) · [GAP v1.4.0](19-gap-v1.4.0.md) (`78d355d`, milestone `M17`) · [GAP v1.3.0](07-gap-v1.3.0.md) (`ee23f7a`, milestone `M16`).

## 1. Trạng thái upstream & Workspace Pin

`../GraphProtocol` đang ở bản **GAP v2.0.1** kèm chuỗi commit mới nhất **`d39280a`** (`M21` Adaptive Hardware-Symbiotic Engine + `M20 r7–r12` security hardening + `fips204 0.5.2` + `WP-M16-02` Declarative Local/IPC/SSH Peer Transports):

| Trường | Giá trị |
|---|---|
| Commit (`HEAD`) | `d39280af1c25214b8ad8cedca972c4f069ffc8ce` (`origin/main`, phía trên tag `v2.0.1` `21f113fa0bd36294f423f676f2f89f4bd1f266ac`) |
| Tag / `origin/main` | Tag `v2.0.1` (`21f113f`), `HEAD == origin/main == d39280a`, working tree sạch |
| Chuỗi commit chính sau tag `v2.0.1` | `6028542` (`fips204 0.5.2` cho `RUSTSEC-2026-0707` + sửa `<\|>` sanitizer span chồng lấp) → `2092d45` (bump manifest lên `2.0.1` + nhả `SlotGuard` trước khi send) → `912826c` (**Declarative `unix://`, `stdio://`, `ssh://` local peer transports trong `gap.toml`**, `FED-020`..`022`, `FED-025`, `FED-027`, `OPS-050`, `OPS-052`, `SEC-062`, `TM-08`) → `d39280a` (đồng bộ docs/skill/starter config) |
| An toàn & dependencies | `40/40` crate workspace GAP `#![forbid(unsafe_code)]`; `0` crate ngoài mới (`gap-ngc-peer` chỉ dùng dep đã có trong workspace) |
| Rust / Resolver | `resolver = "3"`, `rust-version = "1.98.1"` (`edition = "2021"` cho Omni Utility crates) |

## 2. Năng lực mới GAP v2.0.1 (`M21` + `M20 r7–r12`) được khai thác

| Hạng mục | Thành phần trong Omni Utility | Chi tiết |
|---|---|---|
| **Cấu hình Adaptive Engine `[engine]` (`OPT-006`..`OPT-016`, `ADR-057`..`ADR-059`)** | `configs/gap.toml`, `configs/gap.prod.toml`, `AppState.engine_config` | Khai báo tường minh `[engine]` (`bloom_semi_join`, `idempotency_shield`, `quantized_vector_mode = "auto"`, `redactor_automaton`, `cedar_bitset_eval`, `slot_pool_ring`, `semi_join_selectivity_threshold = 0.20`, `bloom_fpr = 0.01`, `max_bloom_bytes = 262144`) và tự động kiểm chứng qua `GapConfig::validate()`. |
| **Telemetry `HardwareProfile` & `[engine]` khi khởi động** | `crates/omni-utility-server/src/main.rs` | Ghi nhận `simd_tier`, `cache_line_bytes`, `recommended_hot_shards`, `quantized_vector_mode`, `redactor_automaton`, `cedar_bitset_eval`, `bloom_semi_join`, `idempotency_shield` ở cả 3 nhánh khởi động (`thread_per_core`, `work_stealing`, `no-http`). |
| **Declarative Local/IPC/SSH Peer Transports (`d39280a`, `FED-020`..`022`, `FED-025`, `FED-027`, `SEC-062`, `TM-08`)** | `crates/omni-utility-gap/Cargo.toml`, `crates/omni-utility-server/Cargo.toml`, `configs/policies/omni-utility.cedar`, `configs/gap.toml`, `configs/gap.prod.toml` | Bật mặc định feature `federation-peer` (`gap-server/adapter-peer`, `0` crate ngoài mới); thêm rule Cedar `permit-omni-utility-peer-t2-read` (yêu cầu scope `peer:read`, giữ chặn mutation `T2` chưa duyệt); bổ sung mẫu khai báo `unix://`, `stdio://` (bắt buộc `sha256` 64-hex), và `ssh://` (`ssh_identity_file`, `ssh_known_hosts_file`). |
| **Inbound NGC Subgraph Modes (`FED-020`, `FED-021`, `ngc_serve.rs`)** | `crates/omni-utility-gap/src/ngc_serve.rs`, `crates/omni-utility-cli/src/main.rs`, `crates/omni-utility-server/src/main.rs`, `Cargo.toml`, `crates/omni-utility-tools/Cargo.toml`, `crates/omni-utility-tools/src/image/helpers.rs` | Thêm `omni-utility ngc (--stdio \| --uds [PATH]) [--module MOD] [--blob-dir DIR]` và `omni-utility-server --ngc-stdio / --ngc-uds [<SOCK>] --ngc-module <MOD>` (`NGC_MAX_FRAME_BYTES = 16 MiB`, runtime `current_thread` gọn nhẹ cho `SandboxLauncher` `RLIMIT_NPROC=16`, fallback thư mục artifact ghi được trong sandbox) để Supergraph cha mount thẳng Omni Utility theo Mô hình B (`stdio://`) hoặc Mô hình C (`unix://`). Trên macOS, bỏ feature `avif-native` (Homebrew `libdav1d` bị Seatbelt `SEC-070` chặn `dyld` mở `/usr/local/opt/...`) và ưu tiên giải mã AVIF bằng `/usr/bin/sips` của hệ thống (fallback `ffmpeg`/`dav1d` CLI, thư mục tạm fallback `current_dir()`); các nền tảng khác (Linux/CI) giữ `avif-native` qua `[target.'cfg(not(target_os = "macos"))'.dependencies]`. |
| **Mở rộng `omni-utility doctor` lên 10 mục (`branches.peers`, `engine.adaptive`, `agent.providers`)** | `crates/omni-utility-gap/src/doctor.rs` | Thêm `check_peer_branches` (`branches.peers`): kiểm socket UDS không symlink/đúng loại socket (`FED-020`), kiểm `ExecAllowList` + SHA-256 cho `stdio://` (`FED-021`/`SEC-062`), kiểm file khóa/known_hosts không symlink cho `ssh://` (`FED-022`), thêm `agent.providers` kiểm tra presets/Laya S1, và in thêm `federation_peer=true/false`, `s1=true/false` trong `features.compiled`; giữ nguyên `check_adaptive_engine` (`engine.adaptive`). |
| **Wave 1–2: 20 AI Provider/Gateway Presets, Laya S1 (`gap-s1` mặc định), `EmbeddedAgent`, `OMNI_UTILITY_A2A_LLM=1`** | `crates/omni-utility-agent/src/{providers,laya,runner,system1}.rs`, `crates/omni-utility-cli/src/main.rs`, `crates/omni-utility-server/src/main.rs`, `configs/providers.example.toml` | Bật mặc định feature `s1` trên `omni-utility-server` và `omni-utility-cli`; thêm 20 presets (`ollama`/`ollama-cloud` `gemma4:31b-cloud`, `gemini` native, `openrouter`, `litellm`, `9router`, `cloudflare`, `vercel`, `azure-openai`, …), lệnh `omni-utility providers [list\|check] [--json]`, `omni-utility system1 decide`, nâng cấp `omni-utility ask` (`--provider`, `--model`, `--base-url`, `--fallback`, `--laya-*`, `--max-turns`, `--out`, `--via-gap`), startup telemetry agent/S1 trên `omni-utility-server`, và opt-in `OMNI_UTILITY_A2A_LLM=1` (`allow_fs = false`). |
| **Kiểm thử E2E & CLI `v2.0.1` (`d39280a`)** | `crates/omni-utility-gap/src/doctor.rs`, `crates/omni-utility-gap/tests/gateway_e2e.rs`, `crates/omni-utility-cli/tests/cli_integration.rs` | `doctor_v201_validates_declarative_local_peers_and_flags_bad_unix_stdio_ssh`, `gap_v201_declarative_local_unix_peer_t2_isolation_spotlighting_and_config_validation`, cùng 4 test CLI mới (`cli_providers_list_json_covers_ollama_cloud_gateways_and_gemini`, `cli_ask_mock_ollama_gemma4_tool_loop_writes_artifacts_to_out_dir`, `cli_ask_laya_system1_routes_and_escalates_to_fallback_provider`, `cli_system1_decide_laya_candle_offline_roundtrip`). |

## 3. Feature Matrix (`omni-utility-server` & `omni-utility-cli`)

Cập nhật sau Wave 2:
- `omni-utility-server`: `default = ["ipc", "cua", "federation-peer", "s1"]`, `ipc`, `cua`, `http3`, `s1` (nối `omni-utility-gap/s1` + `gap-server/s1`), `federation-peer` (nối `omni-utility-gap/federation-peer` + `gap-server/adapter-peer`), `adapters-all`, `full`.
- `omni-utility-cli`: `default = ["s1"]`, `s1 = ["omni-utility-gap/s1", "gap-server/s1"]`.

## 4. Kiểm chứng (đã xác minh sau nâng cấp `d39280a`; tổng cuối Wave 2 do coordinator cập nhật)

| Gate | Kết quả |
|---|---|
| `./scripts/check_gap_version.sh` & `git -C ../GraphProtocol status -s` | `HEAD == origin/main == d39280af1c25214b8ad8cedca972c4f069ffc8ce`, working tree sạch |
| `cargo fmt -p omni-utility-* -- --check` | **PASS** |
| `cargo clippy --workspace --all-targets -- -D warnings -A deprecated` | **PASS** |
| `cargo check -p omni-utility-server --features s1` / `http3` / `full` | **PASS** cả 3 profile |
| `cargo test --workspace` | **196 passed, 0 failed, 0 ignored** (`agent`: 42, `cli`: 1+25, `core`: 7, `gap`: 22+20+3, `server`: 1, `tools`: 50+8+2+2+2+2+1+8) |
| `cargo build -p omni-utility-cli -p omni-utility-server` & `--release` | **PASS** (`otool -L` macOS: chỉ liên kết `/System/Library/` và `/usr/lib/`, `0` Homebrew dylib) |
| `python3 scripts/check_plans.py` & `diff -q tools.json` | `ok: 522 tool plans, 12 category plans`; 2 bản `tools.json` đồng nhất |
| Live smoke test (`omni-utility ngc --stdio` & `doctor`) | `ngc --stdio --module text` trả `{"status":"SERVING","version":"0.1.0"}` (exit `0`); Dev (`configs/gap.toml`): **10/10 PASS**, `branches.peers` = `adapter-peer compiled in (unix/stdio/ssh/grpc/http)`, `features.compiled` = `cua=true, federation_peer=true, s1=true, sharded_branches=12, tools=522, meta_ops=5` |
