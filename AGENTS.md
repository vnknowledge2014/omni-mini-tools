# Repository Guidelines

AI-assistant guide for Omni Utility (Infinite Agent Labs). Facts below are verified against the current tree; counts come from the registry and tests, never from prose.

## Project Overview

Omni Utility (a product designed by Infinite Agent Labs) is a clean-room Rust suite of 522 developer, data, text, PDF, image, design, calculation, file, media, and business tools. Two surfaces:

- **`omni-utility` CLI** — `list`/`describe`/`providers [list|check]`/`run`/`batch`/`system1 {status,build,discover,probe,route,decide}`/`ask` (incl. `--provider`, `--model`, `--base-url`, `--fast-provider`, `--fast-model`, `--fallback`, `--laya-*`, `--max-turns`, `--out`, `--via-gap`), plus GAP v2.2.0 `doctor` (12 checks incl. `branches.peers`, `branches.m22_m23`, `a2a.profile`, `engine.adaptive`, & `agent.providers`), `search`, `decide`, `schema`, `approvals {list,decide}`, `exec` (`--framing auto|json|binary`, `--batch`, `--pipelined`), `mcp --stdio`, `ngc {--stdio,--uds}` (inbound NGC subgraph server for parent Supergraphs, Models B & C), and `hub {start,status,stop}`. Default features: `["s1"]`.
- **`omni-utility-server`** — multi-mode Graph Agent Protocol (GAP v2.2.0, `cf8fba4`) gateway built on `EmbeddedGateway` + `TransportModeController` exposing GraphQL, MCP, A2A (dual-tier `[a2a]` runtime profile + `OmniUtilityFleetRuntimeProvider`, optional `OMNI_UTILITY_A2A_LLM=1` fallback, `allow_fs = false`), AG-UI, `/artifacts/{id}/{filename}`, local UDS IPC (NDJSON + `GAPB` v1), inbound NGC (`--ngc-stdio`, `--ngc-uds`, `--ngc-module`), offline PQC LAN, `WorkStealing`/`ThreadPerCore` (`SO_REUSEPORT`) HTTP topologies, `[engine]` Adaptive Engine + agent/A2A startup telemetry (`a2a_profile`, `a2a_fleet_introspection`, `s1_compiled`, `s1_router`, `a2a_llm_enabled`, `primary_provider`, `primary_model`), default `ipc` + `cua` + `federation-peer` + `s1` (`adapter-browser`, `adapter-computer`, `adapter-peer` incl. declarative `unix`/`stdio`/`ssh` local peers, `gap-s1`), and optional `docs`, `lsp`, `media`, `code-wasm`, `http3`, `adapters-all`, and `full` features.

The tool registry is embedded at compile time; the agent and GAP layers build on it.

## Architecture & Data Flow

Layered workspace (6 crates):

| Layer | Crate | Responsibility |
|---|---|---|
| Registry/types | `omni-utility-core` | `tools.json` embedded via `include_str!`, `ToolMeta`, `ToolOutput`, `ToolError`, `ErrorCode`, `ExecuteOptions`, `sanitize_filename`, `effective_now_utc`, `matches_category`, `search_tools` |
| Execution | `omni-utility-tools` | 10 dispatch modules + 2 helpers (`common.rs`, `crypto.rs`) + `qr_pro.rs`, `schemas.rs` (per-tool JSON Schema/enums/examples for 522 tools + 5 meta-ops), O(1) `LazyLock<HashMap>` dispatch, `EgressGuard`+`gap-net` HTTP egress, byte/artifact caps |
| AI | `omni-utility-agent` | VI/EN router, 5 meta-tools (incl. bounded DAG `omni_utility_task`), enriched `describe()`, `System1` (`MEM_CACHE` + `gap-models` + `LayaDecisionRouter` via `gap-s1`), `EmbeddedAgent` (`runner.rs`), `ProviderKind` (20 presets incl. Ollama Local/Cloud, OpenAI, Anthropic, Gemini native, OpenRouter, LiteLLM, 9Router, Cloudflare/Vercel AI Gateway, Azure OpenAI, Groq, DeepSeek, Mistral, xAI, Together, Fireworks, vLLM, LM Studio, llama.cpp), fallback chain & `providers.toml`/`yaml` loader (`api_key_env` only) |
| Protocol | `omni-utility-gap` | 12 sharded branches + backwards-compatible `OmniUtilityConnector`, `OmniUtilityArtifactStore`, `OmniUtilityA2aTextAgent` (structured `search`/`describe`/`run` + NL), `OmniUtilityFleetRuntimeProvider` (`[a2a]` enterprise fleet introspection), `OmniUtilityDecisionService`, `approvals.rs` (multi-approval extraction/draining), `build_omni_utility_gateway` |
| CLI | `omni-utility-cli` | Binary `omni-utility`; manual argv parsing (no clap); `LocalIpcClient` UDS + in-process `EmbeddedGateway` fallback |
| Gateway | `omni-utility-server` | Multi-mode GAP server (`--stdio`, `--local-ipc`, `--http`, `--no-http`, `--lan`, `--topology`, `--shards`, `--config`) |

Data flow:

`User/LLM → omni-utility CLI | omni-utility-server (EmbeddedGateway: HTTP/MCP/A2A/AG-UI/UDS/LAN) → OmniUtilityBranchConnector / OmniUtilityConnector | omni-utility-agent → omni_utility_tools::execute → O(1) module run() → ToolOutput (JSON result + artifacts)`

Key facts:

- Registry: **522 tools** in `crates/omni-utility-core/data/tools.json`. The JSON is keyed by slug; `omni-utility-core` copies each key into `meta.slug`. `docs/registry/tools.json` is the duplicate read by all Python scripts — keep both in sync (script validation silently follows the docs copy, not the embedded one).
- Dispatch modules and counts (`omni-utility-tools`): `image` 107, `text` 89, `calc` 80, `dev` 66, `pdf` 61, `data` 39, `design` 30, `file` 26, `media` 14, `business` 10 (10 dispatch modules + 2 helpers `common.rs` and `crypto.rs`, plus `qr_pro.rs` routed via `file`). Helpers exported on `omni_utility_tools`: `MODULE_NAMES`, `module_for_slug`, `slugs_for_module`, `is_nondeterministic_slug`, `is_network_slug`.
- The 12 catalog categories (`image`, `utilities`, `security`, …) do **not** map 1:1 to the 10 code modules; `omni_utility_core::matches_category(meta, cat)` checks both primary `meta.category` and `meta.categories` (so e.g. `vietqr` has primary `"business"` and matches both `"business"` and `"utilities"`).
- GAP v2.2.0 sharded branches (**12 default branches** via `EmbeddedGatewayBuilder::with_branch` + `wrap_in_process_connector_with_redactor`): 10 `T0` compute branches (`omni_utility_text..omni_utility_business`), 1 `T0` meta branch (`omni_utility_meta` exposing the 5 `omni_utility_*` meta-ops), and 1 `T1` isolated network branch (`omni_utility_net` exposing `http_request`). Optional M19/M20 `[[branches]]` `protocol = "browser"` / `"computer"` CUA branches auto-mount as `TrustTier::T2` (default `cua` feature, zero extra crates, Cedar `cua:read`/`cua:act` + four-eyes isolation, `CUA-014` cache exclusion, `CUA-015` tier priority, multi-row `computerListWindows` / `computerFindNodes` fixed in `v1.5.1`). Optional M22/M23 `protocol = "docs"` / `"lsp"` / `"media"` branches and `code-wasm` grammar plugins are exposed via opt-in Cargo features (`docs`, `lsp`, `media`, `code-wasm`, NOT enabled by default) with Cedar scope `workspace:read` for T1 read-only Execute. `OmniUtilityConnector` also remains available for single-branch / conformance use with all 527 fields (522 tools + 5 `omni_utility_*` meta-ops). Runtime profiles support `[server.runtime]`, `[gateway.fast_path]`, `[exec.micro_batch]`, `[engine]` (`M21` Adaptive Engine: `OPT-006`..`OPT-016`), `[a2a]` dual-tier runtime profiles (`lite`/`enterprise`, `fleet_introspection` gated by `fleet:inspect` + mTLS/IPC), `M20 r7–r12` GraphQL/MCP/AG-UI/A2A/`submitTask` hardening, optional `[router]` v2 providers (leaving local `OmniUtilityDecisionService` active with `NOUL` `{"true","false"}` criteria when `provider = "disabled"`), and optional dual-stack `--http3` / `server.http3_listen` (`--features http3`).
- `Query` vs `Mutation` split in GAP: pure deterministic tools are `OpKind::Query` (`SE_NONE`, safe for `ResponseCache`); non-deterministic RNG/keygen/wall-clock tools (`omni_utility_tools::is_nondeterministic_slug`) are `OpKind::Mutation` (`SE_NONE`, `dryRun: true`, skipped by `ResponseCache`); `http_request` is `OpKind::Mutation` (`SE_IRREVERSIBLE`) on `omni_utility_net` (`T1`).

## Key Directories

- `crates/` — all workspace members (see table above).
- `configs/` — `gap.toml` (dev profile, zero fake `[[branches]]` entries, `ResponseCache`, `[federation] node_id = "omni-utility-gateway"`, `policy_dir = "policies"`), `gap.prod.toml` (hardened prod template), and `policies/` (`schema.cedarschema` extended with `transport_origin`/`transport_uid`/`transport_fingerprint`, `omni-utility.cedar` with `INV-05` `omni_utility_net` discovery isolation); `configs/.gap/` is generated runtime state (`audit.db`, `tasks.db`, `idempotency.db`, `context.db`, `receipt-signing.key`, `blobs/`). Deleting `configs/.gap/` resets server state.
- `docs/registry/` — `tools.json` (522 tools); source of truth for Python scripts (kept identical to `crates/omni-utility-core/data/tools.json`).
- `docs/plans/` — core numbered plans (`00-…`–`08-…`, `19-…`–`22-…`) plus **generated** `tools/` (522 plans) and `categories/` (12 plans); `index.md` is generated by `scripts/gen_plans.py` and lists all core/GAP plans and category inventories.
- `docs/reports/` — generated selftest outputs; `docs/evidence/` — fixture evidence convention (`<slug>/case-NN.*`), currently placeholder only.
- `scripts/` — plan validation/generation, site bundle sync/verify (`build_site.py`), selftest runner, GAP pin check.
- `site/` — static GitHub Pages site (`index.html`, `styles.css`, `app.js`, `DESIGN.md`, `copy-deck.md`, `llms.txt`, `.nojekyll`, synced `data/tools.json`, and 4 product-rendered PNGs under `assets/`).
- `tests/fixtures/` — integration fixture convention (`<slug>/case-01.input.json` + `expected.*`); only `README.md` exists today.
- `assets/` — `pdfium/libpdfium.dylib` and `fonts/{NotoSans.ttf,NotoSansMono.ttf}` (both fonts embedded once in `omni-utility-tools/src/common.rs`).

## Development Commands

```bash
# Build (plain cargo build builds omni-utility-cli + deps; omni-utility-server builds EmbeddedGateway)
cargo build
cargo build --release -p omni-utility-cli        # -> target/release/omni-utility
cargo build -p omni-utility-server               # uses embed-minimal + embed-ipc

# Test / lint / gates (run all after behavior changes)
cargo test --workspace                    # plain `cargo test` runs only default-members (`omni-utility-cli`)
cargo fmt -p omni-utility-core -p omni-utility-tools -p omni-utility-agent -p omni-utility-gap -p omni-utility-cli -p omni-utility-server -- --check
cargo clippy --workspace --all-targets -- -D warnings -A deprecated
python3 scripts/check_plans.py            # registry=522, tool plans, all docs links, index + 00–04
./scripts/check_gap_version.sh            # requires ../GraphProtocol git checkout

# Run
./target/debug/omni-utility list --json
./target/debug/omni-utility run word-counter --input '{"text":"xin chào"}'
./target/debug/omni-utility ask 'gộp pdf'
./target/debug/omni-utility system1 build          # build embedding cache; route|status also exist
./target/debug/omni-utility exec '{ word_counter(input: { text: "xin chào" }) { ok result } }' --no-daemon
./target/debug/omni-utility mcp --stdio
./target/debug/omni-utility hub start              # status | stop also supported
cargo run -p omni-utility-server -- --config configs/gap.toml

# Selftest reports (requires cargo build -p omni-utility-cli first)
python3 scripts/run_all_tools.py          # writes docs/reports/522-tool-selftest.{json,csv,md}
```

**Formatting rule:** NEVER run `cargo fmt --all` blindly when working with `../GraphProtocol` path dependencies — always scope `cargo fmt` with `-p omni-utility-*` (e.g. `cargo fmt -p omni-utility-cli`). Never touch `../GraphProtocol`.

Single target: `cargo test -p omni-utility-tools --test coverage` (2 tests). Single test by name: `cargo test -p omni-utility-core registry_has_all_tools` (with `-- --exact`, the full path `tests::registry_has_all_tools` is required; the short name matches zero tests).

## Code Conventions & Common Patterns

- **Tool handlers are synchronous.** Async lives in `omni-utility-agent`, `omni-utility-gap`, `omni-utility-server`, and `omni-utility-cli` (`ask`, `system1`, `exec`, `mcp`, `hub`). In `omni-utility-gap`, synchronous tool execution runs inside `tokio::task::spawn_blocking`.
- **No unsafe:** `#![forbid(unsafe_code)]` at the root of the four library crates (`omni-utility-core`, `omni-utility-tools`, `omni-utility-agent`, `omni-utility-gap`).
- **Error handling:** `thiserror` only in `omni-utility-core`. `ToolError { code, message, field?, hint? }`; `ErrorCode` variants are PascalCase (`InvalidArgument`, `NotFound`, …) and serialize as SCREAMING_SNAKE_CASE (`INVALID_ARGUMENT`, …). Use `ToolError::invalid/field/hint`; unregistered slug → `NotFound`, registered without a handler → `UnsupportedFormat`, disallowed local file read or SSRF → `NetworkDenied`. User-facing messages, tool catalog texts, CLI/server messages, identifiers, and doc comments are English (intentional Vietnamese locale/i18n data pools, collation, word-reading, VietQR bank names, `lang == "vi"` passphrase list, and bilingual routing triggers are preserved).
- **Handler pattern:** each category module declares `pub const SLUGS: &[&str]` and `pub fn run(slug, input, opts) -> Result<ToolOutput>`, usually a `match slug` returning `serde_json::json!` values plus `Artifact` entries (`Artifact::new` sanitizes filenames via `omni_utility_core::sanitize_filename`). Input helpers live in `omni-utility-tools/src/common.rs` (`str_field`, `u64_or`, `bool_or`, `bytes`, `NOTO_SANS_TTF`, …). `crypto.rs` provides the shared AES-GCM/PBKDF2 envelope.
- **Dispatch & caps:** `execute()` in `crates/omni-utility-tools/src/lib.rs` validates the slug, uses `DISPATCH_MAP` (`LazyLock<HashMap>`), then enforces BOTH `opts.max_output_bytes` on serialized `out.result` and `opts.max_total_artifact_bytes` (64 MiB default each) across `out.artifacts`.
- **Execution options & security boundaries:** `ExecuteOptions` carries `locale`, `base64`, `now`, `max_output_bytes`, `max_total_artifact_bytes`, and `allow_fs` (default `false`; `ExecuteOptions::local_cli()` sets `allow_fs: true` for local CLI `run`/`batch`/`ask`). Date/time tools use `omni_utility_core::effective_now_utc(opts)`. `omni-utility-gap` always keeps `allow_fs: false`. `omni-utility-cli`'s `write_artifacts` sanitizes and verifies `target.parent() == Some(out_dir)` (SEC-C3). `http-request` enforces `gap_sec::egress::EgressGuard` + `gap_net::HttpClient` with no caller-supplied `allow_private` bypass.
- **Artifacts & SHA-256:** Binary payloads stay as `Artifact.bytes`; `omni-utility-cli` writes them raw to files via `write_artifacts`; `omni-utility-gap` projects them uniformly in both `query()` and `mutate()` with real **SHA-256** (`sha2::Sha256`), `/artifacts/{id}/{filename}` URL via `OmniUtilityArtifactStore`, and inline `base64` (`<= 256 KiB` or `options.base64 == true`, bounded by remaining response bytes).
- **Naming:** tool slugs are English kebab-case (`word-counter`, `merge-pdf`, `pro-qr-generator`); GAP fields are English snake_case (`word_counter`, `pro_qr_generator`, `http_request`); categories are English (`utilities`, `business`, `developer`, …); Rust identifiers and JSON input/output keys are English; meta-tools are `omni_utility_*`; constants are `SLUGS`, `META_OPS`, `CATEGORY_LABELS`, `MODULE_NAMES`; config structs end in `Config`; results are `ToolOutput`, `RouteDecision`, `AssistantTurn`.
- **Routing & Agent:** lexical router (29 VI/EN rules, boundary hits `>= 0.78`, score capped `0.95`, URL-safe colon extraction) runs first after `SEC-H2` injection screening and `is_complex_for_system1_fast_path` complexity pre-gate (short-colon payloads stay fast); `System1` semantic fallback (`embeddinggemma-2:740m` / `openai_compatible`) and optional decision router (`LayaDecisionRouter` via `gap-s1`: `auto`, `ollama`, `laya_serve`/`vega`, `receptron_laya`, `jev`, `jev_lts`, `gemini_decisions`, `gemini_decision_1`, offline `laya_candle`) run only when lexical confidence `< System1Config::from_env().threshold` (default `DEFAULT_SYSTEM1_THRESHOLD = 0.75`) and NEVER override `is_prompt_injection` refusals (SEC-H2). Direct execution checks `can_execute_direct_fast_path` (missing structured required inputs escalate). Selective routing enforces `NEEDS_LLM_ESCALATION_THRESHOLD = 0.50`, `S1_MIN_TOP2_MARGIN = 0.25`, and conformal abstention (`abstain`, `low_confidence`, `route=review`, `prediction_set.len() > 1`; ignoring `unbound` per `ADR-054`). On escalation, `System1::pre_route_tools` injects `[OMNI_RELEVANT_TOOLS]` (max 5, filtering `http-request` when `!allow_network_tools` per `INV-05`, reusing Laya/semantic hits with zero double calls) after the static prompt prefix. `EmbeddedAgent` / `run_llm_with_meta_executor_with_options` supports `[system1]` + `fast_provider` / `fast_timeout_secs` in `providers.toml` (strictly no plaintext `api_key`, credential-isolated local Ollama fast tier, 18s default timeout + 300s cooldown circuit breaker), `compact_tool_output` (`12_000` chars cap), duplicate-failed-call guard (`DUPLICATE_FAILED_CALL`), up to `max_turns` (default 8, clamped `1..=16`), and 20 `ProviderKind` presets. A2A NL LLM fallback is opt-in via `OMNI_UTILITY_A2A_LLM=1` (`allow_fs = false`).
- **Hard limits:** batch 32 (`MAX_BATCH_SIZE`), task steps 16 (`MAX_TASK_STEPS`), JSON output 64 MiB (`DEFAULT_MAX_OUTPUT_BYTES`), total artifacts 64 MiB (`DEFAULT_MAX_ARTIFACT_BYTES`), GAP `GapConfig` max request body 16 MiB (`16777216`, `configs/gap.toml` uses `4194304`), GAP deadline 30 s, provider HTTP timeout 90 s, embedding timeout 120 s.
- **Composition & state:** `build_omni_utility_gateway` constructs `EmbeddedGateway` in-process from `ServerFile` + `OmniUtilityArtifactStore`; persistent state lives under `configs/.gap/` (SQLite stores, `blobs/`, `receipt-signing.key`, `snapshot_cache/`) and `~/.cache/omni-utility/` (System-1 embeddings).
- **Formatting:** rustfmt defaults via `cargo fmt -p omni-utility-*`; the workspace has no `rustfmt.toml` or clippy config.
- **No stubs or fake outputs.** Unsupported functionality must return `UnsupportedFormat`/`UnsupportedCodec`, never placeholder output. A tool is "done" only when its tests and plan are updated.

## Important Files

- `Cargo.toml` — workspace members (`resolver = "3"`, `rust-version = "1.98.1"`), shared deps, GAP path deps (`gap-server` with `embed-minimal`, `embed-ipc`).
- `crates/omni-utility-core/src/lib.rs` — registry, types, error codes, `ExecuteOptions`, `sanitize_filename`, `effective_now_utc`, `matches_category`, `search_tools`.
- `crates/omni-utility-core/data/tools.json` — embedded 522-tool registry (edit together with `docs/registry/tools.json`).
- `crates/omni-utility-tools/src/lib.rs` — `execute`/`dispatch` (`DISPATCH_MAP`); `schemas.rs` (`ToolInputSpec`, 522 tools + 5 meta-ops); 10 category handlers (`business.rs`, `file.rs` incl. `qr_pro.rs` studio QR engine, `media.rs` plus module directories `calc/`, `data/`, `design/`, `dev/`, `image/`, `pdf/`, `text/`) + `common.rs`/`crypto.rs`; `tests/{coverage,contracts,robustness,security_and_fixes,overhaul_pdf_image,overhaul_calc_biz_design,overhaul_text_data_dev_file_media}.rs`.
- `crates/omni-utility-agent/src/` — `lib.rs` (router, 5 meta-tools, enriched `describe()`), `providers.rs` (20 presets, Gemini native, fallback chain, `providers.toml`/`yaml` loader), `laya.rs` (`LayaDecisionRouter` via `gap-s1`), `runner.rs` (`EmbeddedAgent`, `run_llm_with_meta_executor`), `system1.rs` (embeddings + `MEM_CACHE` + `route_detailed`).
- `crates/omni-utility-gap/src/` — sharded connectors (`describe()` with per-op schemas, SDL docstrings, and permission/approval annotations), `OmniUtilityConnector`, `OmniUtilityArtifactStore`, `OmniUtilityA2aTextAgent`, `OmniUtilityDecisionService`, `approvals.rs` (`extract_pending_approvals`, `drain_task_approvals`), `ngc_serve.rs` (`serve_ngc_stdio`, `serve_ngc_uds` / `serve_ngc_uds_with_ready`, sandbox-safe `open_ngc_artifact_store`), `build_omni_utility_gateway`, `tests/{ngc_conformance,gateway_e2e}.rs`.
- `crates/omni-utility-cli/src/main.rs` — `list|describe|providers|run|batch|ask|system1|doctor|search|decide|schema|approvals|exec|mcp|ngc|hub`, env loader; `tests/cli_integration.rs`.
- `crates/omni-utility-server/src/main.rs` — multi-mode GAP server bootstrap (`--stdio`, `--local-ipc`, `--http`, `--no-http`, `--lan`, `--config`) with default `s1`.
- `configs/` — `gap.toml`, `gap.prod.toml`, `providers.example.toml`, `policies/{schema.cedarschema,omni-utility.cedar}`.

## Runtime/Tooling Preferences

- **Rust:** `edition = "2021"` for Omni Utility crates, `resolver = "3"`, `rust-version = "1.98.1"` matching sibling GraphProtocol (local toolchain is `1.100.1`).
- **Build tooling:** Cargo workspace with `Cargo.lock` present — pure Rust workspace; `scripts/*.py` are stdlib-only (`python3`, no requirements file).
- **Required sibling checkout:** `../GraphProtocol` provides `gap-*` crates as path dependencies. Every cargo invocation needs it (workspace loading fails otherwise). `scripts/check_gap_version.sh` verifies HEAD matches `origin/main` (honors `GAP_ROOT`, default `../GraphProtocol`) and needs network (`git fetch`). Current pin: GAP **v2.2.0** commit `cf8fba4` (above tag `1aa5e2d`; includes M22 `v2.1.0`, `v2.1.1` cross-platform fixes, and M23 `v2.2.0`: `[a2a]` dual-tier runtime profiles & fleet introspection, `ArtifactRef`, opt-in `docs`/`lsp`/`media`/`code-wasm` adapters, Live LibreOffice UNO bridge, and AI video providers); details in `docs/plans/24-gap-v2.2.0.md` (and historical `docs/plans/23-gap-v2.0.1.md`, `docs/plans/22-gap-v1.5.1.md`, `docs/plans/21-gap-v1.5.0.md`, `docs/plans/20-gap-v1.4.1.md`, `docs/plans/19-gap-v1.4.0.md`, `docs/plans/07-gap-v1.3.0.md`).
- **PDFium:** bundled `assets/pdfium/libpdfium.dylib` is macOS **x86_64** only. Resolution order: `$OMNI_UTILITY_PDFIUM` → `assets/pdfium/libpdfium.dylib` (relative to cwd) → Homebrew paths. Run from the repo root or set `OMNI_UTILITY_PDFIUM`; Linux/Windows must set it. Only rendering paths need it; other PDF tools use `pdf-extract`, `lopdf`, or `printpdf` (creation).
- **Ollama / Providers / Embeddings / Laya S1:** default `http://127.0.0.1:11434`, model `gemma4:31b-cloud`; 20 presets via `list_provider_presets()` (`ollama`, `ollama-cloud` w/ `OMNI_UTILITY_OLLAMA_CLOUD_API_KEY`→`OLLAMA_API_KEY`, `openai`, `anthropic`, `gemini` native, `openrouter`, `litellm`, `9router`, `cloudflare`, `vercel`, `azure-openai`, `groq`, `deepseek`, `mistral`, `xai`, `together`, `fireworks`, `vllm`, `lmstudio`, `llamacpp`) configured via `OMNI_UTILITY_PROVIDERS_FILE` / `~/.omni-utility/providers.toml` (template: `configs/providers.example.toml`, strictly `api_key_env`). System1 embeddings: `embeddinggemma-2:740m` (`OMNI_UTILITY_SYSTEM1_*`, `ollama` / `openai_compatible`, `OMNI_UTILITY_SYSTEM1_BATCH_SIZE` default `1`, cache `~/.cache/omni-utility/tool_embeddings.json`, `OMNI_UTILITY_SYSTEM1_AUTO_BUILD` defaults off). Laya S1 decision router: `OMNI_UTILITY_S1_DECISION_PROVIDER` (`laya_serve`/`vega`, `receptron_laya`, `jev`, `jev_lts`, `gemini_decisions`, `gemini_decision_1`, offline `laya_candle`), `OMNI_UTILITY_LAYA_ENDPOINT`, `OMNI_UTILITY_LAYA_MODEL`. A2A NL LLM fallback: `OMNI_UTILITY_A2A_LLM=1`.
- **CLI env file:** `~/.omni-utility/env` is read only by `omni-utility` (not `omni-utility-server`), `KEY=VALUE` lines (both key and value trimmed), never overrides already-set variables.
- **Version control:** Git repository tracking `origin` (`git@github.com:vnknowledge2014/omni-mini-tools.git`) on `main`; runtime state (`configs/.gap/`) and build outputs (`target/`) are gitignored.
- **CI/CD:** `.github/workflows/ci.yml` runs formatting, clippy, plan validation, registry parity, site bundle verification, and workspace tests on `push`/`pull_request` to `main`. `.github/workflows/pages.yml` deploys `site/` to GitHub Pages, and `.github/workflows/release.yml` (with `.github/release.yml`) builds 4-platform release archives (`x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-pc-windows-msvc`) + `SHA256SUMS.txt` on SemVer tags `v*.*.*` (requires `GRAPHPROTOCOL_TOKEN` while `GraphProtocol` is private and active Actions billing).

## Testing & QA

- **Frameworks:** built-in `libtest` plus `#[tokio::test]`; plain `assert!`/`assert_eq!`.
- **Contract & security enforcement:**
  - `omni-utility-core`: asserts registry length **522**, category matching (`vietqr`), diacritic search, `sanitize_filename`, and `ExecuteOptions` / `effective_now_utc`.
  - `omni-utility-tools/tests/coverage.rs`: executes every registry slug (`every_registered_slug_has_a_handler`, `every_slug_is_routed`); missing handlers are detected by English message substrings (`handler does not support` / `no handler registered`), so edit those messages with care.
  - `omni-utility-tools/tests/robustness.rs`: calls every slug with one shared synthetic input under `catch_unwind` — proves no panic, not full correctness.
  - `omni-utility-tools/tests/contracts.rs`: 8 output-correctness contract tests (sha256, base64, TOTP, loan math, contrast, QR PNG/SVG, `pro_qr_contract` 6-format + `rxing`, PDF/zip roundtrips).
  - `omni-utility-tools/tests/security_and_fixes.rs`: verifies SEC-C1 (`allow_fs` + size cap incl. `pro-qr-generator` `logo_path`), SEC-C2 (`EgressGuard` SSRF blocking), SEC-C4 (real PDF redaction), SEC-H3 (in-memory QR), and module-level correctness fixes (`pdf-to-webp` skips cleanly if native x86_64 `libpdfium.dylib` cannot load on ARM64).
  - `omni-utility-agent`: unit tests for router thresholds, URL colon preservation, `omni_utility_task` DAG bindings/cycle/step limits, `build_openai_payload` / `build_anthropic_payload`, `System1` `MEM_CACHE`, `l2_normalize`, and SEC-H2 injection refusal preservation.
  - `omni-utility-gap/tests/ngc_conformance.rs`: runs `gap-conformance` NGC kit (13 checks) against `OmniUtilityConnector` and `OmniUtilityBranchConnector`.
  - `omni-utility-gap/tests/gateway_e2e.rs`: full `EmbeddedGateway` E2E suite (12 branches, `__search`, `/artifacts/{id}/{filename}`, `foreach`, `Query.gap.pipeline`, `Query.gap.decide`, `ResponseCache` vs `Mutation`, Cedar allow/deny, `allow_fs: false`, `mutate` idempotency/`dry_run`, A2A dual-mode).
  - `omni-utility-cli/tests/cli_integration.rs`: CLI binary integration tests (`list`, `describe`, `run`, `batch`, `ask`, SEC-C3 traversal check, `--stdin` non-UTF8, `exec --no-daemon`).
- **Fixtures:** `tests/fixtures/README.md` documents `tests/fixtures/<slug>/case-01.input.json` + `case-01.expected.json`, fixture data < 100 KB, and hashes for PDF/image outputs; `.txt`/`.bin` and `meta.json` belong to `docs/evidence/`. No test reads `tests/fixtures/` yet.
- **Self-contained contract tests:** `omni-utility-tools/src/{data,text,dev}/mod.rs` include deterministic roundtrip contract tests (`data_conversion_and_text_roundtrip_contracts`, `text_transform_codec_extract_and_markdown_contracts`, `dev_formatters_and_minifiers_contracts`).
- **Selftest (`scripts/run_all_tools.py`):** runs each tool twice (sample input, `{}`) through `target/release/omni-utility` (fallback `target/debug/omni-utility`) with a 90 s timeout and writes `docs/reports/522-tool-selftest.{json,csv,md}` using dynamic UTC date (`datetime.now(timezone.utc)`) and verifying `http-request` returns `NETWORK_DENIED` on loopback SSRF probe (no `allow_private`). Current report (`2026-12-26`): **522/522 PASS**, 0 FAIL/NEEDS_INPUT/UNSUPPORTED/TIMEOUT, 254 artifacts, 44.1 s measured across 1,044 invocations, 0 empty-input internal errors (`154` OK / `368` expected error).
- **Plan workflow:** add tools/plans under `docs/plans/tools/<category>/<slug>.md`; `python3 scripts/gen_plans.py` unconditionally rewrites all 522 tool plans, 12 category plans, and `index.md` from `docs/registry/tools.json`, so never run it to "refresh" hand-edited plans. Validate with `scripts/check_plans.py` after any doc move.
