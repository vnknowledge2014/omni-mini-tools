# GraphProtocol integration & pin — v2.2.0 (`cf8fba4`)

Cập nhật: 2026-12-30 (nâng cấp đầy đủ GAP `v2.0.1` `d39280a` -> `v2.2.0` `cf8fba4`, gồm Mức 1 vá tương thích `Cargo.lock` + Mức 2 `[a2a]` dual-tier runtime profile, `OmniUtilityFleetRuntimeProvider`, opt-in features `docs`/`lsp`/`media`/`code-wasm`, `doctor` 12 mục, Cedar policies, và E2E tests).

> Tài liệu trước đó: [GAP v2.0.1](23-gap-v2.0.1.md) (`d39280a`) · [GAP v1.5.1](22-gap-v1.5.1.md) (`8c01842`, milestone `M20`) · [GAP v1.5.0](21-gap-v1.5.0.md) (`735dd86`, milestone `M19`) · [GAP v1.4.1](20-gap-v1.4.1.md) (`01fd2e6`, milestone `M18`) · [GAP v1.4.0](19-gap-v1.4.0.md) (`78d355d`, milestone `M17`) · [GAP v1.3.0](07-gap-v1.3.0.md) (`ee23f7a`, milestone `M16`).

## 1. Trạng thái upstream & Workspace Pin

`../GraphProtocol` đang ở bản **GAP v2.2.0** kèm commit mới nhất **`cf8fba4`** (`M22 v2.1.0` + `v2.1.1` cross-platform + `M23 v2.2.0`):

| Trường | Giá trị |
|---|---|
| Commit (`HEAD`) | `cf8fba4a3fd1e5311958b3b6ab36a3f45e7bcc7f` (`origin/main`, phía trên tag `v2.2.0` `1aa5e2d4850c7eab3faa5042777f1a673178cd0f`) |
| Chuỗi tag chính | `v2.1.0` (`4705e762f783d51d3c980966feb629b7e580f417`) → `v2.1.1` (`ef50c8740946f610a6b4ef931bf35d23c9ffddf0`) → `v2.2.0` (`1aa5e2d4850c7eab3faa5042777f1a673178cd0f`) → `cf8fba4` |
| Lockfile fix | `cargo update -p flate2` (`1.1.11 -> 1.2.0`) để gỡ xung đột cùng major do `gap-ngc-docs v2.2.0` qua `gap-server/adapters-all`; giữ nguyên major version của các crate tool (`lopdf 0.35`, `zip 2`, `sha2 0.10`, `reqwest 0.12`) |
| An toàn & crates | `43/43` crate workspace GAP `#![forbid(unsafe_code)]`; `18` protocol adapters (`+docs`, `+lsp`, `+media`) |
| Rust / Resolver | `resolver = "3"`, `rust-version = "1.98.1"` (`edition = "2021"` cho Omni Utility crates) |

## 2. Năng lực mới GAP v2.2.0 (`M22` + `v2.1.1` + `M23`) được tích hợp

| Hạng mục | Thành phần trong Omni Utility | Chi tiết |
|---|---|---|
| **A2A Dual-Tier Runtime Profile & Fleet Introspection (`PROF-001`..`008`, `ADR-060`)** | `crates/omni-utility-gap/src/{a2a,gateway,lib}.rs`, `configs/gap.toml`, `configs/gap.prod.toml`, `configs/policies/omni-utility.cedar` | Thêm `OmniUtilityFleetRuntimeProvider` gắn qua `builder.with_a2a_fleet_provider(...)` (mô tả `T0` cô lập tenant, sanitize qua shared `Redactor`, không lộ secret/URL/hostname). Mặc định `runtime_profile = "lite"`, `fleet_introspection.enabled = false` (`/a2a/v1/fleet/runtime` trả `404`, `AgentCard` ẩn extension URI); chế độ `"enterprise"` yêu cầu `require_mtls_or_ipc = true` (bắt buộc ở `prod`), trần `T1`, và Cedar scope `fleet:inspect`. |
| **Opt-in M22/M23 Adapter Features** | `crates/omni-utility-gap/Cargo.toml`, `crates/omni-utility-server/Cargo.toml`, `configs/gap.toml`, `configs/gap.prod.toml` | Giữ default features gọn nhẹ (`ipc`, `cua`, `federation-peer`, `s1`); mở feature tùy chọn `docs` (`adapter-docs`), `lsp` (`adapter-lsp`), `media` (`adapter-media`), và `code-wasm` (`code-wasm-grammars`) + cập nhật `adapters-all`. Bổ sung mẫu cấu hình comment cho Obsidian/PDF/Office + Live LibreOffice UNO bridge (`DOC-001`..`016`), LSP pinning (`LSP-001`..`008`), và Media/AI video providers (`MED-001`..`014`) cùng Cedar rule `permit-omni-utility-t1-workspace-read` (`workspace:read`). |
| **Startup telemetry `[a2a]`** | `crates/omni-utility-server/src/main.rs` | Cập nhật banner & log `GAP v2.2.0`; thêm `a2a_profile` và `a2a_fleet_introspection` ở cả 3 nhánh khởi động (`thread_per_core`, `work_stealing`, `no-http`). |
| **Mở rộng `omni-utility doctor` lên 12 mục (`a2a.profile`, `branches.m22_m23`)** | `crates/omni-utility-gap/src/doctor.rs`, `crates/omni-utility-cli/tests/cli_integration.rs` | Đổi `GAP_TARGET_VERSION = "2.2.0"`; cập nhật `features.compiled` (`docs`, `lsp`, `media`, `code_wasm`); thêm `check_a2a_profile` (`PROF-001`/`005`/`006`) và `check_m22_m23_branches` (kiểm tra feature flag, symlink/loại file, `libreoffice_sandbox`, `uno_bridge`, LSP `sha256` qua `ExecAllowList`, media `max_cost_micros`/`http://`, grammar plugin `sha256`). |
| **Kiểm thử Unit & E2E v2.2.0** | `crates/omni-utility-gap/src/doctor.rs`, `crates/omni-utility-gap/tests/gateway_e2e.rs` | Thêm `doctor_v220_validates_a2a_profile_and_fleet_introspection`, `doctor_v220_validates_m22_m23_branches_and_flags_violations`, và `gap_v220_a2a_runtime_profile_fleet_introspection_and_m22_m23_config_hardening` (xác minh `AgentCard` zero-leak, `lite` `404`, `enterprise` plain HTTP `403`, redaction canary trên provider, và 5 cấu hình vi phạm `PROF-005`/`PROF-006`/`LSP-003`/`DOC-005`/`MED-005`). |

## 3. Feature Matrix (`omni-utility-gap` & `omni-utility-server`)

- `omni-utility-gap`: `default = ["cua", "federation-peer", "s1"]`, tùy chọn `docs`, `lsp`, `media`, `code-wasm`.
- `omni-utility-server`: `default = ["ipc", "cua", "federation-peer", "s1"]`, `http3`, `docs`, `lsp`, `media`, `code-wasm`, `adapters-all = ["cua", "federation-peer", "docs", "lsp", "media", "gap-server/adapters-all"]`, `full = ["ipc", "cua", "http3", "s1", "federation-peer"]`.

## 4. Kiểm chứng

| Gate | Kết quả |
|---|---|
| `./scripts/check_gap_version.sh` | `HEAD == origin/main == cf8fba4a3fd1e5311958b3b6ab36a3f45e7bcc7f` (`ok: GraphProtocol is at latest origin/main`; `../GraphProtocol` có sẵn 3 mục untracked `gap.toml`, `ops/supergraph/`, `policies/supergraph/` — không chỉnh sửa) |
| `cargo fmt -p omni-utility-* -- --check` | **PASS** (đã format lại `doctor.rs` và `gateway_e2e.rs`, exit `0`) |
| `cargo clippy --workspace --all-targets -- -D warnings -A deprecated` | **PASS** (0 warnings, `2m 11s`) |
| Feature matrix (`omni-utility-server`) | **PASS** cả 4 profile: `--features docs,lsp,media` (`5m 40s`), `--features code-wasm` (`5m 43s`), `--features full` (`5m 11s`), `--features http3` (`15.37s`) |
| `cargo test --workspace` | **206 passed, 0 failed, 0 ignored** (`agent`: 47, `cli`: 1+26, `core`: 7, `gap`: 24+22+3, `server`: 1, `tools`: 50+8+2+2+2+2+1+8) |
| `python3 scripts/check_plans.py` & `diff -q tools.json` | `ok: 522 tool plans, 12 category plans`; 2 bản `tools.json` đồng nhất |
| Live smoke (`omni-utility doctor`) | `configs/gap.toml`: **12 passed, 0 warnings, 0 failed (ok=true)** (`GAP v2.2.0`); `configs/gap.prod.toml`: **12 passed, 0 warnings, 0 failed (ok=true)** (`GAP v2.2.0`) |
