# Omni Utility — A product designed by Infinite Agent Labs

> **Languages:** **English** · [Tiếng Việt (README.vi.md)](README.vi.md) · [Website (GitHub Pages)](https://vnknowledge2014.github.io/omni-mini-tools/) · [Releases](https://github.com/vnknowledge2014/omni-mini-tools/releases)

A clean-room suite of **522 native Rust utility tools** designed and built by **Infinite Agent Labs**, with per-tool documentation, full **Graph Agent Protocol v2.2.0** integration (`../GraphProtocol`, `cf8fba4`, including `M21` Adaptive Engine + `M22 v2.1.0` + `v2.1.1` + `M23 v2.2.0`: `[a2a]` dual-tier runtime profiles & fleet introspection, `OmniUtilityFleetRuntimeProvider`, opt-in `docs`/`lsp`/`media`/`code-wasm` adapters, and declarative `unix`/`stdio`/`ssh` local peers) via `EmbeddedGateway` (Work-Stealing & Thread-per-Core `SO_REUSEPORT`, `GAPB` v1 binary/batch/pipelined IPC, `[gateway.fast_path]`, `[engine]` Adaptive Engine, System-1 `Query.gap.decide` v2 & `NOUL` `{"true","false"}` criteria, M19/M20 `browser`/`computer` `T2` adapters, optional dual-stack `--features http3`), and a 5-meta-tool AI agent.

## Status

| Item | Result |
|---|---|
| Tools in registry | **522/522** |
| Routed handlers | **522/522** (10 dispatch modules + 2 helpers + `qr_pro.rs`, `O(1)` lookup, tested by `coverage.rs`) |
| Categories | 12 |
| GAP connector | 12 sharded branches (`omni_utility_text..omni_utility_business`, `omni_utility_meta` `T0` + `omni_utility_net` `T1`) + `OmniUtilityConnector` (`13/13` `gap-conformance`) |
| Gateway | Multi-mode `omni-utility-server` (`EmbeddedGateway`, `TransportModeController`, `/graphql`, `/mcp`, `/a2a`, `/ag-ui`, `/artifacts/{id}/{filename}`, `--stdio`; defaults: `ipc`, `cua`, `federation-peer`, `s1`) |
| Security & Policy | Cedar (`configs/policies/`), `allow_fs` gating (SEC-C1), `EgressGuard` + `gap-net` SSRF block (SEC-C2), SEC-C3 path traversal guard, SEC-C4 PDF content redaction |
| Agent | 5 meta-tools (including bounded DAG `omni_utility_task`) + `EmbeddedAgent` + **20 AI provider/gateway presets** (Ollama Local/Cloud `gemma4:31b-cloud`, OpenAI, Anthropic, Google Gemini native, OpenRouter, LiteLLM, 9Router, Cloudflare/Vercel AI Gateway, Azure OpenAI, Groq, DeepSeek, Mistral, xAI, Together, Fireworks, vLLM, LM Studio, llama.cpp; `providers.toml` fallback chain) + **dual-tier `fast_provider`** (18s timeout + 5m circuit breaker, cloud API key isolation) + bilingual EN/VI router + complexity pre-gate + required-input guard + **`[OMNI_RELEVANT_TOOLS]` pre-routed discovery** (`INV-05`, reuses Laya/semantic hits) + tool-output compaction + duplicate-failure guard + System-1 `MEM_CACHE` & `gap-models` + **Ollama native `/api/tags` discovery (`auto`/`ollama`) & Laya / Vega-U / `LayaCandle` / Jev / Gemini Decisions** (`gap-s1`, `top2_margin`, `prediction_set`, `needs_llm >= 0.50`) + `A2aTextAgentHandler` (opt-in `OMNI_UTILITY_A2A_LLM=1`, `allow_fs = false`) + `Query.gap.decide` |
| Selftest | **522/522 PASS**, 0 FAIL, 254 artifacts, 44.1s measured (`http-request` blocks SSRF with `NETWORK_DENIED`, `154` OK / `368` expected error / `0` internal/panic; 2026-12-26) — [report 2026-12-26](docs/reports/522-tool-selftest.md) |
| Workspace tests | **206 passed, 0 failed, 0 ignored** (`cargo test --workspace`) |
| AI Providers & System-1 | `omni-utility providers [list\|check] [--json]`; template [`configs/providers.example.toml`](configs/providers.example.toml) (`api_key_env` only, plaintext secrets rejected); Ollama local & cloud `gemma4:31b-cloud`; embeddings `embeddinggemma-2:740m` / `openai_compatible`; Laya S1 `laya_serve`/`vega`, offline `laya_candle`, `jev_lts`, `gemini_decisions` |
| GAP | v2.2.0 commit `cf8fba4` (above tag `v2.2.0` `1aa5e2d`; latest `origin/main`, `M22 v2.1.0` + `v2.1.1` + `M23 v2.2.0`, `[a2a]` dual-tier profiles & fleet introspection, opt-in `docs`/`lsp`/`media`/`code-wasm`) — [details](docs/plans/24-gap-v2.2.0.md) |
| Plans | master + 12 categories + 522 tools |
| Website & CI/CD | GitHub Pages static bundle [`site/`](site/) (`scripts/build_site.py`, 522-tool explorer, GAP v2.2.0 diagram, `DESIGN.md`, `llms.txt`) + `.github/workflows/{ci,pages,release}.yml` & `.github/release.yml` (4-platform matrix: Linux x86_64, macOS ARM64/Intel, Windows x86_64) |

## Build

```bash
# Clone the sibling GraphProtocol checkout (required path dependency)
git clone https://github.com/vnknowledge2014/GraphProtocol.git ../GraphProtocol

cargo build                                               # debug omni-utility-cli + core/tools/agent
cargo build --release -p omni-utility-cli -p omni-utility-server
cargo build -p omni-utility-server                        # EmbeddedGateway (ipc + cua + federation-peer + s1 defaults; optional docs, lsp, media, code-wasm, http3, adapters-all, full)
```

Requirements:

- Rust ≥ `1.98.1` (tested with `1.100.1`; `resolver = "3"`).
- `assets/fonts/NotoSans.ttf` — OFL font, bundled (embedded once in `omni-utility-tools/src/common.rs`).
- `assets/pdfium/libpdfium.dylib` — bundled for macOS x86_64; set `OMNI_UTILITY_PDFIUM` on ARM64, Linux, or Windows.
- Local Ollama (`gemma4:31b-cloud` + `embeddinggemma-2:740m`) or `~/.omni-utility/env` for provider API keys.
- GraphProtocol at `../GraphProtocol` (path dependency: `git clone https://github.com/vnknowledge2014/GraphProtocol.git ../GraphProtocol`) — do not modify that upstream repo.

## NixOS & Nix Flakes

> **Important (SHA-256 Git repository):** `omni-mini-tools` uses Git's `sha256` object format. Nix fetchers (`github:` and `git+https:`) currently expect SHA-1 hashes and fail with `mismatched algorithms: client sha1; server sha256`. Use the **`tarball+https://`** URL below. The sibling `GraphProtocol` input uses SHA-1 and is fetched automatically by `flake.nix`.

Run directly or install into your user profile:

```bash
# Run CLI directly
nix run "tarball+https://github.com/vnknowledge2014/omni-mini-tools/archive/refs/heads/main.tar.gz" -- doctor

# Install both omni-utility and omni-utility-server into your profile
nix profile install "tarball+https://github.com/vnknowledge2014/omni-mini-tools/archive/refs/heads/main.tar.gz"

# Enter the development shell (Rust >= 1.98.1, pkg-config, cmake, perl, protobuf, dav1d on Linux)
nix develop "tarball+https://github.com/vnknowledge2014/omni-mini-tools/archive/refs/heads/main.tar.gz"
```

Declarative NixOS service (`nixosModules.default` runs `omni-utility-server` under `DynamicUser`, `StateDirectory = "omni-utility"`, and strict systemd hardening with store Cedar policies):

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    omni-utility.url = "tarball+https://github.com/vnknowledge2014/omni-mini-tools/archive/refs/heads/main.tar.gz";
  };

  outputs = { nixpkgs, omni-utility, ... }: {
    nixosConfigurations.my-host = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        ./configuration.nix
        omni-utility.nixosModules.default
        {
          services.omni-utility = {
            enable = true;
            listenAddress = "127.0.0.1:37712";
            topology = "work_stealing"; # or "thread_per_core" with shards = 4;
            localIpc = false;
            openFirewall = false;
            # environmentFile = "/run/secrets/omni-utility.env"; # GEMINI_API_KEY, OPENAI_API_KEY, etc.
          };
        }
      ];
    };
  };
}
```

If you prefer running the prebuilt Linux release tarball directly on NixOS instead of building from source, enable `nix-ld` with the runtime libraries needed by `avif-native` (`dav1d`):

```nix
programs.nix-ld = {
  enable = true;
  libraries = with pkgs; [
    stdenv.cc.cc.lib
    dav1d
  ];
};
```

## CLI

```bash
# List / describe
./target/release/omni-utility list
./target/release/omni-utility list --category utilities --json | jq length   # includes vietqr
./target/release/omni-utility describe merge-pdf

# Run a tool and write artifacts safely (allow_fs: true in local CLI, SEC-C3 sanitization)
./target/release/omni-utility run word-counter --input '{"text":"Xin chào thế giới"}'
./target/release/omni-utility run qr-generator --input '{"text":"https://example.com","size":512}' --out /tmp/out
./target/release/omni-utility run pro-qr-generator --input '{"url":"https://infiniteagentlabs.com","utm_source":"print","preset":"adobe-modern","dot_style":"fluid","marker_border":"leaf","marker_center":"circle","gradient_type":"linear","gradient_colors":["#2563EB","#7C3AED"],"logo_icon":"star","frame":"bottom-banner","frame_text":"SCAN ME","formats":["all"]}' --out /tmp/out
./target/release/omni-utility batch --file calls.json

# AI providers & gateways (20 presets + fallback chain; template: configs/providers.example.toml)
./target/release/omni-utility providers list [--json]
./target/release/omni-utility providers check [--json]

# Agent: EmbeddedAgent + System-1 (lexical + embeddings + optional Laya/Vega-U/LayaCandle), multi-provider fallback; add --via-gap for GAP GraphQL/ApprovalGate
./target/release/omni-utility ask 'count words in: hello world'
./target/release/omni-utility ask --via-gap --no-daemon 'đếm từ trong: xin chào thế giới'
./target/release/omni-utility ask --provider ollama-cloud --model gemma4:31b-cloud --fast-provider ollama/qwen3:1.7b --fallback openrouter/google/gemini-2.5-flash --out /tmp/out 'create qr: https://example.com'
./target/release/omni-utility ask --provider openai --base-url https://api.openai.com/v1 --laya-provider laya_serve --laya-url http://127.0.0.1:8000 --laya-model vega --max-turns 6 'plan a pdf workflow'

# System-1 embeddings (embeddinggemma-2:740m / openai_compatible) & Laya/Ollama decision router (auto, ollama, laya_serve/vega, offline laya_candle, jev_lts, gemini_decisions)
./target/release/omni-utility system1 status
./target/release/omni-utility system1 build
./target/release/omni-utility system1 discover [--url http://127.0.0.1:11434]
./target/release/omni-utility system1 probe --provider laya_candle
./target/release/omni-utility system1 route 'first convert json to yaml and then hash sha256'
./target/release/omni-utility system1 decide --provider laya_candle --state 'merge three pdf files' --question 'Pick category' --option pdf='PDF tools' --option text='Text tools'

# GAP v2.2.0: Diagnostics (12 checks), Discovery, Decision, Schema, Approvals, Local Hub UDS (NDJSON + GAPB v1), and MCP stdio
./target/release/omni-utility doctor [--config configs/gap.toml] [--json]
./target/release/omni-utility search 'word count' [--first 10] [--framing auto|json|binary] [--no-daemon]
./target/release/omni-utility decide --state '{"summary":"ok"}' --questions '[...]' [--no-daemon]
./target/release/omni-utility schema [--branch omni_utility_text] [--no-daemon]
./target/release/omni-utility approvals list [--socket /path/hub.sock] [--no-daemon]
./target/release/omni-utility approvals decide --task <TASK_ID> --approval <APPROVAL_ID> --decision APPROVE|DENY [--note TEXT] [--no-daemon]
./target/release/omni-utility hub start [--socket /path/hub.sock] [--config configs/gap.toml]
./target/release/omni-utility hub status [--socket /path/hub.sock]
./target/release/omni-utility hub stop [--socket /path/hub.sock]
./target/release/omni-utility exec '{ word_counter(input: { text: "xin chào" }) { ok result } }' [--vars '{}'] [--framing auto|json|binary] [--no-daemon]
./target/release/omni-utility exec --batch queries.json [--socket /path/hub.sock]
./target/release/omni-utility exec --pipelined queries.json [--socket /path/hub.sock]
./target/release/omni-utility mcp --stdio [--config configs/gap.toml]
# Inbound NGC Subgraph Server (mount Omni Utility as a child subgraph inside a parent Supergraph — no HTTP server required)
./target/release/omni-utility ngc --stdio [--module all|text|...|meta|net] [--blob-dir DIR]
./target/release/omni-utility ngc --uds [/path/ngc.sock] [--module all|text|...|meta|net] [--blob-dir DIR]
```

## GAP Gateway (`omni-utility-server`) & Cedar Security

```bash
# Multi-mode server (HTTP Work-Stealing / Thread-per-Core + optional local IPC / offline PQC LAN / MCP stdio)
cargo run -p omni-utility-server -- --config configs/gap.toml
cargo run -p omni-utility-server -- --config configs/gap.toml --topology thread_per_core --shards 4
cargo run -p omni-utility-server -- --stdio --config configs/gap.toml
cargo run -p omni-utility-server -- --local-ipc /tmp/omni-utility.sock --no-http
cargo run -p omni-utility-server -- --http 127.0.0.1:37712 --lan
```

Flags for `omni-utility-server`: `--config <path>` (or first positional argument, default `configs/gap.toml`), `--stdio`, `--ngc-stdio`, `--ngc-uds [<socket>]`, `--ngc-module <mod>`, `--local-ipc [<socket>]`, `--http <addr>`, `--http3 <addr>` (requires `--features http3` + TLS), `--no-http`, `--lan`, `--topology <work_stealing|thread_per_core>`, `--shards <N>`, `--help`.

GAP v2.2.0 (`cf8fba4`) configs in `configs/gap.toml` (dev) and `configs/gap.prod.toml` (prod) include `[server.runtime]` (`topology`, `wait_strategy`, `tcp_nodelay`, `listen_backlog`), `[gateway.fast_path]` (`operation_cache_enabled`, `operation_cache_max_entries`, `pre_parse_response_cache`), `[exec.micro_batch]`, `[engine]` (`M21` Adaptive Engine), `[a2a]` dual-tier runtime profile (`runtime_profile = "lite" | "enterprise"`, `fleet_introspection` guarded by `require_mtls_or_ipc = true` & Cedar `fleet:inspect`), optional `[router]` v2 providers (`gemini_decisions` / `jev_lts` / `laya_serve` — feature `s1` is compiled in by default), opt-in `OMNI_UTILITY_A2A_LLM=1` for A2A NL multi-turn fallback (`allow_fs = false`), optional M19/M20 `[[branches]]` `protocol = "browser"` / `"computer"` (`TrustTier::T2`, Cedar `cua:read`/`cua:act` + four-eyes), optional declarative local/IPC/SSH peers (`protocol = "peer"`, `transport = "unix" | "stdio" | "ssh"`, `FED-020`..`022`, `peer:read`), and optional M22/M23 `docs`/`lsp`/`media` (`--features docs|lsp|media|code-wasm`, Cedar `workspace:read`). See the 20 AI provider/gateway and System-1 template in [`configs/providers.example.toml`](configs/providers.example.toml).

Quick HTTP check:

```bash
curl -s http://127.0.0.1:37712/healthz
curl -s -X POST http://127.0.0.1:37712/graphql \
  -H 'content-type: application/json' \
  -d '{"query":"{ word_counter(input: {text: \"xin chào\"}) { ok slug result } }"}'

# Binary artifacts download over the digest-protected route:
# GET /artifacts/{id}/{filename}
```

### Security & Cedar Posture

- **Network isolation (`omni_utility_net` / SEC-C2)**: `http-request` is isolated on the `TrustTier::T1` branch (`OpKind::Mutation`), backed by `gap_sec::egress::EgressGuard` + `gap_net::HttpClient` (no `allow_private` bypass; blocks loopback, private, IMDS, and redirects).
- **Black-box discovery with GraphQL (`GAP-QL`) as the primary syntax**: `/graphql`, `/mcp` (`gap_query`/`gap_mutate`/`gap_describe`), `/a2a` (`{ data: { gapql } }` and text commands `search`, `describe`, `run <slug> <json>`), `/ag-ui` (`forwardedProps.gapql`), and `omni-utility exec` all execute `GAP-QL`. `describe`, SDL docstrings, and `annotations` expose input schemas, enums, runnable examples, and trust/approval labels from `omni_utility_tools::schemas`.
- **Cedar policies (`configs/policies/{schema.cedarschema,omni-utility.cedar}`)**: enforce `transport_origin`, `tenant`, `scopes`, `trust`, and `sideEffect`; hide `omni_utility_net` from callers lacking `omni-utility:net` / `admin:schema` / `admin:policy` (`INV-05`), and require `omni-utility:net` plus four-eyes approval (`ApprovalGate`) for `Execute`/`Mutate` on `omni_utility_net` (`IRREVERSIBLE`). `omni_utility_gap::approvals` drains all `pendingApprovals` / `tasks.nodes[*]` across sequential `decideApproval` rounds.
- **Gateway hardening**: `configs/gap.toml` targets dev (`allow_anonymous = true`, `response_cache` enabled, `policy_dir = "policies"`); `configs/gap.prod.toml` targets prod (`allow_anonymous = false`, disables GraphQL field suggestions `GQL-063`, restricts introspection `GQL-064`, `four_eyes_approval = true`, PQC TLS `hybrid_preferred`, `[limits.cluster_quota]`).
- **Local FS isolation (SEC-C1)**: `omni-utility-gap` always executes with `allow_fs: false`, blocking local file reads over `/graphql` and `/mcp`.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings -A deprecated
cargo fmt -p omni-utility-core -p omni-utility-tools -p omni-utility-agent -p omni-utility-gap -p omni-utility-cli -p omni-utility-server -- --check
python3 scripts/check_plans.py
```

Test suites:
- `omni-utility-core`: registry, category matching, diacritic search, filename sanitization, and `ExecuteOptions` unit tests.
- `omni-utility-tools`: `contracts`, `coverage`, `robustness`, `security_and_fixes`.
- `omni-utility-agent`: router, `omni_utility_task` DAG, 20 provider presets, Gemini native / Azure OpenAI / Anthropic / Ollama payloads, fallback chain + secret redaction, `LayaDecisionRouter` (`laya_serve`, `laya_candle`), `EmbeddedAgent`, and `System1` (`MEM_CACHE`, SEC-H2).
- `omni-utility-gap`: unit tests, `ngc_conformance` (13/13 `gap-conformance` NGC kit), and `gateway_e2e` (`EmbeddedGateway` E2E).
- `omni-utility-cli`: `cli_integration` (`list`, `describe`, `providers`, `run`, `batch`, `ask` + mock Ollama/Laya fallback, `system1 decide`, `doctor` 12 checks, SEC-C3, `--stdin`, `exec`).

> Do not run `cargo fmt --all`, so path dependencies under `../GraphProtocol` remain untouched. `-A deprecated` only silences deprecation warnings from external dependencies.

## Structure

```text
crates/omni-utility-core/      types + 522-tool registry + sanitize_filename + search_tools
crates/omni-utility-tools/     10 dispatch modules + 2 helpers (common.rs, crypto.rs) + qr_pro.rs + tests
crates/omni-utility-gap/       12 sharded branches + OmniUtilityConnector + ArtifactStore + A2A + Decide + Gateway
crates/omni-utility-agent/     5 meta-tools (omni_utility_task DAG) + EmbeddedAgent + 20 provider presets + System1 + Laya S1
crates/omni-utility-cli/       binary `omni-utility` (list/describe/providers/run/batch/ask/system1/doctor/exec/mcp/ngc/hub)
crates/omni-utility-server/    binary `omni-utility-server` (multi-mode GAP server; default ipc/cua/federation-peer/s1)
configs/                gap.toml (dev), gap.prod.toml (prod), providers.example.toml, policies/ (Cedar schema + rules)
flake.nix               Nix Flake (packages, apps, devShells, overlays, nixosModules) + flake.lock
nix/                    package.nix (buildRustPackage) and module.nix (NixOS systemd service)
site/                   static GitHub Pages site (522-tool explorer, DESIGN.md, llms.txt, 4 PNG assets)
.github/                workflows/{ci,pages,release}.yml + release.yml categorized notes
docs/plans/             master + category + tool + engine plans
docs/registry/          inventory JSON
```

## Known Limitations

- `redact-pdf` removes text inside content streams before drawing redaction boxes; encrypted PDFs or unsupported Form XObjects return `UNSUPPORTED_FORMAT` instead of fake masking.
- Audio recording, screen capture, and webcam tools require client-supplied PCM/frames; native handlers do not open hardware devices directly.
- Video frame extraction requires client-supplied `frames` or an external `ffmpeg` binary; see the media plan.
- PDF rendering requires `libpdfium` (`OMNI_UTILITY_PDFIUM`); text extraction uses `pdf-extract` with `lopdf` fallback.

> PDF encryption note: the PDF encrypt/decrypt tools in `crates/omni-utility-tools/src/pdf/crypto.rs` support **ISO 32000-2 AES-256 (V5/R6)** alongside **AES-128** and **RC4-128**.

Per-tool plans, decisions, and tests: [`docs/plans/00-master-plan.md`](docs/plans/00-master-plan.md).

## License

Released under **Apache License 2.0** — see [`LICENSE`](LICENSE). Designed and built by **Infinite Agent Labs**.
