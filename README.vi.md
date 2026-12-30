# Omni Utility — A product designed by Infinite Agent Labs

> **Ngôn ngữ:** [English (README.md)](README.md) · **Tiếng Việt** · [Website (GitHub Pages)](https://vnknowledge2014.github.io/omni-mini-tools/) · [Releases](https://github.com/vnknowledge2014/omni-mini-tools/releases)

Bộ **522 công cụ tiện ích Rust native** do **Infinite Agent Labs** thiết kế và phát triển, kèm tài liệu từng công cụ, tích hợp đầy đủ **Graph Agent Protocol v2.2.0** (`../GraphProtocol`, `cf8fba4`, gồm `M21` Adaptive Engine + `M22 v2.1.0` + `v2.1.1` + `M23 v2.2.0`: `[a2a]` dual-tier runtime profile & fleet introspection, `OmniUtilityFleetRuntimeProvider`, opt-in `docs`/`lsp`/`media`/`code-wasm` adapters, declarative `unix`/`stdio`/`ssh` local peers) qua `EmbeddedGateway` (Work-Stealing & Thread-per-Core `SO_REUSEPORT`, `GAPB` v1 binary/batch/pipelined IPC, `[gateway.fast_path]`, `[engine]` Adaptive Engine, System-1 `Query.gap.decide` v2 & `NOUL` `{"true","false"}` criteria, M19/M20 `browser`/`computer` `T2` adapters, tùy chọn dual-stack `--features http3`) và AI agent 5 meta-tool.

## Trạng thái

| Hạng mục | Kết quả |
|---|---|
| Tool trong registry | **522/522** |
| Handler được route | **522/522** (10 dispatch modules + 2 helpers + `qr_pro.rs`, `O(1)` lookup, test `coverage.rs`) |
| Category | 12 |
| GAP connector | 12 sharded branches (`omni_utility_text..omni_utility_business`, `omni_utility_meta` `T0` + `omni_utility_net` `T1`) + `OmniUtilityConnector` (`13/13` `gap-conformance`) |
| Gateway | `omni-utility-server` đa chế độ (`EmbeddedGateway`, `TransportModeController`, `/graphql`, `/mcp`, `/a2a`, `/ag-ui`, `/artifacts/{id}/{filename}`, `--stdio`; mặc định bật `ipc`, `cua`, `federation-peer`, `s1`) |
| Bảo mật & Policy | Cedar (`configs/policies/`), `allow_fs` gating (SEC-C1), `EgressGuard` + `gap-net` SSRF block (SEC-C2), SEC-C3 path traversal guard, SEC-C4 redaction nội dung PDF |
| Agent | 5 meta-tool (có `omni_utility_task` DAG thật) + `EmbeddedAgent` + **20 AI provider/gateway presets** (Ollama Local/Cloud `gemma4:31b-cloud`, OpenAI, Anthropic, Google Gemini native, OpenRouter, LiteLLM, 9Router, Cloudflare/Vercel AI Gateway, Azure OpenAI, Groq, DeepSeek, Mistral, xAI, Together, Fireworks, vLLM, LM Studio, llama.cpp; fallback chain `providers.toml`) + **dual-tier `fast_provider`** (timeout 18s + 5m circuit breaker, cách ly API key cloud) + router VI/EN + complexity pre-gate + required-input guard + **`[OMNI_RELEVANT_TOOLS]` pre-routed discovery** (`INV-05`, tái sử dụng Laya/semantic hits) + tool-output compaction + duplicate-failure guard + System-1 `MEM_CACHE` & `gap-models` + **Ollama native `/api/tags` discovery (`auto`/`ollama`) & Laya / Vega-U / `LayaCandle` / Jev / Gemini Decisions** (`gap-s1`, `top2_margin`, `prediction_set`, `needs_llm >= 0.50`) + `A2aTextAgentHandler` (tùy chọn `OMNI_UTILITY_A2A_LLM=1`, `allow_fs = false`) + `Query.gap.decide` |
| Selftest | **522/522 PASS**, 0 FAIL, 254 artifact, 44.1s measured (`http-request` chặn SSRF `NETWORK_DENIED`, `154` OK / `368` expected error / `0` internal/panic; 2026-12-26) — [báo cáo 2026-12-26](docs/reports/522-tool-selftest.md) |
| Kiểm thử workspace | **206 passed, 0 failed, 0 ignored** (`cargo test --workspace`) |
| AI Providers & System-1 | `omni-utility providers [list\|check] [--json]`; mẫu [`configs/providers.example.toml`](configs/providers.example.toml) (`api_key_env` only, cấm plaintext secret); Ollama local & cloud `gemma4:31b-cloud`; embeddings `embeddinggemma-2:740m` / `openai_compatible`; Laya S1 `laya_serve`/`vega`, `laya_candle` offline, `jev_lts`, `gemini_decisions` |
| GAP | v2.2.0 commit `cf8fba4` (trên tag `v2.2.0` `1aa5e2d`; latest `origin/main`, `M22 v2.1.0` + `v2.1.1` + `M23 v2.2.0`, `[a2a]` dual-tier profiles & fleet introspection, opt-in `docs`/`lsp`/`media`/`code-wasm`) — [chi tiết](docs/plans/24-gap-v2.2.0.md) |
| Kế hoạch | master + 12 category + 522 tool |
| Website & CI/CD | GitHub Pages static bundle [`site/`](site/) (`scripts/build_site.py`, 522-tool explorer, GAP v2.2.0 diagram, `DESIGN.md`, `llms.txt`) + `.github/workflows/{ci,pages,release}.yml` & `.github/release.yml` (4-platform matrix: Linux x86_64, macOS ARM64/Intel, Windows x86_64) |

## Build

```bash
# Clone sibling public GraphProtocol checkout (path dependency bắt buộc)
git clone https://github.com/vnknowledge2014/GraphProtocol.git ../GraphProtocol

cargo build                                               # debug omni-utility-cli + core/tools/agent
cargo build --release -p omni-utility-cli -p omni-utility-server
cargo build -p omni-utility-server                        # EmbeddedGateway (ipc + cua + federation-peer + s1 mặc định; tùy chọn docs, lsp, media, code-wasm, http3, adapters-all, full)
```

Yêu cầu:

- Rust ≥ `1.98.1` (đã test `1.100.1`; `resolver = "3"`).
- `assets/fonts/NotoSans.ttf` — font OFL, đã kèm (embed một lần tại `omni-utility-tools/src/common.rs`).
- `assets/pdfium/libpdfium.dylib` — đã kèm cho macOS x86_64; đặt `OMNI_UTILITY_PDFIUM` nếu dùng ARM64/Linux/Windows.
- Ollama local (`gemma4:31b-cloud` + `embeddinggemma-2:740m`) hoặc `~/.omni-utility/env` cho key provider.
- GraphProtocol ở `../GraphProtocol` (path dependency: `git clone https://github.com/vnknowledge2014/GraphProtocol.git ../GraphProtocol`) — không chỉnh sửa repo upstream này.

## Cài đặt trên NixOS & Nix Flakes

> **Lưu ý quan trọng (Git SHA-256):** repo `omni-mini-tools` dùng định dạng Git object `sha256`. Các fetcher `github:` và `git+https:` của Nix hiện vẫn giả định SHA-1 (lỗi `mismatched algorithms: client sha1; server sha256`), nên hãy dùng URL **`tarball+https://`** bên dưới. Sibling `GraphProtocol` dùng SHA-1 nên `flake.nix` tự tải trực tiếp được.

Chạy ngay hoặc cài vào user profile:

```bash
# Chạy CLI trực tiếp
nix run "tarball+https://github.com/vnknowledge2014/omni-mini-tools/archive/refs/heads/main.tar.gz" -- doctor

# Cài cả omni-utility và omni-utility-server vào profile
nix profile install "tarball+https://github.com/vnknowledge2014/omni-mini-tools/archive/refs/heads/main.tar.gz"

# Mở môi trường phát triển (Rust >= 1.98.1, pkg-config, cmake, perl, protobuf, dav1d trên Linux)
nix develop "tarball+https://github.com/vnknowledge2014/omni-mini-tools/archive/refs/heads/main.tar.gz"
```

Cấu hình dịch vụ NixOS khai báo (`nixosModules.default` chạy `omni-utility-server` với `DynamicUser`, `StateDirectory = "omni-utility"`, systemd hardening và Cedar policies từ Nix store):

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
            topology = "work_stealing"; # hoặc "thread_per_core" kèm shards = 4;
            localIpc = false;
            openFirewall = false;
            # environmentFile = "/run/secrets/omni-utility.env"; # GEMINI_API_KEY, OPENAI_API_KEY, v.v.
          };
        }
      ];
    };
  };
}
```

Nếu muốn chạy trực tiếp binary Linux release dựng sẵn trên NixOS thay vì build từ nguồn, bật `nix-ld` kèm thư viện runtime cho `avif-native` (`dav1d`):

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
# Danh sách / mô tả
./target/release/omni-utility list
./target/release/omni-utility list --category utilities --json | jq length   # gồm cả vietqr
./target/release/omni-utility describe merge-pdf

# Chạy tool, ghi artifact an toàn (allow_fs: true ở local CLI, SEC-C3 sanitize)
./target/release/omni-utility run word-counter --input '{"text":"Xin chào thế giới"}'
./target/release/omni-utility run qr-generator --input '{"text":"https://example.com","size":512}' --out /tmp/out
./target/release/omni-utility run pro-qr-generator --input '{"url":"https://infiniteagentlabs.com","utm_source":"print","preset":"adobe-modern","dot_style":"fluid","marker_border":"leaf","marker_center":"circle","gradient_type":"linear","gradient_colors":["#2563EB","#7C3AED"],"logo_icon":"star","frame":"bottom-banner","frame_text":"SCAN ME","formats":["all"]}' --out /tmp/out
./target/release/omni-utility batch --file calls.json

# AI providers & gateways (20 presets + fallback chain; cấu hình mẫu: configs/providers.example.toml)
./target/release/omni-utility providers list [--json]
./target/release/omni-utility providers check [--json]

# Agent: EmbeddedAgent + System-1 (lexical + embeddings + tùy chọn Laya/Vega-U/LayaCandle), tự fallback nhiều provider; thêm --via-gap để chạy qua GAP GraphQL/ApprovalGate
./target/release/omni-utility ask 'đếm từ trong: xin chào thế giới'
./target/release/omni-utility ask --via-gap --no-daemon 'đếm từ trong: xin chào thế giới'
./target/release/omni-utility ask --provider ollama-cloud --model gemma4:31b-cloud --fast-provider ollama/qwen3:1.7b --fallback openrouter/google/gemini-2.5-flash --out /tmp/out 'tạo qr: https://example.com'
./target/release/omni-utility ask --provider openai --base-url https://api.openai.com/v1 --laya-provider laya_serve --laya-url http://127.0.0.1:8000 --laya-model vega --max-turns 6 'lập kế hoạch xử lý pdf'

# System-1 embeddings (embeddinggemma-2:740m / openai_compatible) & Laya/Ollama decision router (auto, ollama, laya_serve/vega, laya_candle offline, jev_lts, gemini_decisions)
./target/release/omni-utility system1 status
./target/release/omni-utility system1 build
./target/release/omni-utility system1 discover [--url http://127.0.0.1:11434]
./target/release/omni-utility system1 probe --provider laya_candle
./target/release/omni-utility system1 route 'first convert json to yaml and then hash sha256'
./target/release/omni-utility system1 decide --provider laya_candle --state 'merge three pdf files' --question 'Pick category' --option pdf='PDF tools' --option text='Text tools'

# GAP v2.2.0: Diagnostics (12 mục), Discovery, Decision, Schema, Approvals, Local Hub UDS (NDJSON + GAPB v1), và MCP stdio
./target/release/omni-utility doctor [--config configs/gap.toml] [--json]
./target/release/omni-utility search 'dem tu' [--first 10] [--framing auto|json|binary] [--no-daemon]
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
# Inbound NGC Subgraph Server (mount trực tiếp Omni Utility làm subgraph con trong Supergraph cha — không cần HTTP server)
./target/release/omni-utility ngc --stdio [--module all|text|...|meta|net] [--blob-dir DIR]
./target/release/omni-utility ngc --uds [/path/ngc.sock] [--module all|text|...|meta|net] [--blob-dir DIR]
```

## GAP Gateway (`omni-utility-server`) & Bảo mật Cedar

```bash
# Multi-mode server (HTTP Work-Stealing / Thread-per-Core + tùy chọn local IPC / offline PQC LAN / MCP stdio)
cargo run -p omni-utility-server -- --config configs/gap.toml
cargo run -p omni-utility-server -- --config configs/gap.toml --topology thread_per_core --shards 4
cargo run -p omni-utility-server -- --stdio --config configs/gap.toml
cargo run -p omni-utility-server -- --local-ipc /tmp/omni-utility.sock --no-http
cargo run -p omni-utility-server -- --http 127.0.0.1:37712 --lan
```

Flags của `omni-utility-server`: `--config <path>` (hoặc vị trí đầu, mặc định `configs/gap.toml`), `--stdio`, `--ngc-stdio`, `--ngc-uds [<socket>]`, `--ngc-module <mod>`, `--local-ipc [<socket>]`, `--http <addr>`, `--http3 <addr>` (cần `--features http3` + TLS), `--no-http`, `--lan`, `--topology <work_stealing|thread_per_core>`, `--shards <N>`, `--help`.

Cấu hình GAP v2.2.0 (`cf8fba4`) trong `configs/gap.toml` (dev) và `configs/gap.prod.toml` (prod) bao gồm `[server.runtime]` (`topology`, `wait_strategy`, `tcp_nodelay`, `listen_backlog`), `[gateway.fast_path]` (`operation_cache_enabled`, `operation_cache_max_entries`, `pre_parse_response_cache`), `[exec.micro_batch]`, `[engine]` (`M21` Adaptive Engine), `[a2a]` dual-tier runtime profile (`runtime_profile = "lite" | "enterprise"`, `fleet_introspection` bảo vệ bởi `require_mtls_or_ipc = true` & Cedar `fleet:inspect`), mẫu tùy chọn `[router]` v2 (`gemini_decisions` / `jev_lts` / `laya_serve` — feature `s1` đã được biên dịch mặc định), biến môi trường tùy chọn `OMNI_UTILITY_A2A_LLM=1` cho A2A NL multi-turn fallback (`allow_fs = false`), mẫu tùy chọn M19/M20 `[[branches]]` `protocol = "browser"` / `"computer"` (`TrustTier::T2`, Cedar `cua:read`/`cua:act` + four-eyes), mẫu tùy chọn declarative local/IPC/SSH peer (`protocol = "peer"`, `transport = "unix" | "stdio" | "ssh"`, `FED-020`..`022`, `peer:read`), và mẫu tùy chọn M22/M23 `docs`/`lsp`/`media` (`--features docs|lsp|media|code-wasm`, Cedar `workspace:read`). Xem mẫu 20 AI provider/gateway và System-1 tại [`configs/providers.example.toml`](configs/providers.example.toml).

Kiểm tra nhanh qua HTTP:

```bash
curl -s http://127.0.0.1:37712/healthz
curl -s -X POST http://127.0.0.1:37712/graphql \
  -H 'content-type: application/json' \
  -d '{"query":"{ word_counter(input: {text: \"xin chào\"}) { ok slug result } }"}'

# Artifact binary tải qua route bảo vệ theo digest:
# GET /artifacts/{id}/{filename}
```

### Bảo mật & Cedar Posture

- **Network isolation (`omni_utility_net` / SEC-C2)**: `http-request` tách riêng sang branch `TrustTier::T1` (`OpKind::Mutation`), dùng `gap_sec::egress::EgressGuard` + `gap_net::HttpClient` (loại bỏ cờ `allow_private`, chặn loopback/private/IMDS/redirect).
- **Black-box discovery & GraphQL (`GAP-QL`) là cú pháp chính**: mọi kênh `/graphql`, `/mcp` (`gap_query`/`gap_mutate`/`gap_describe`), `/a2a` (`{ data: { gapql } }` lẫn lệnh text `search`, `describe`, `run <slug> <json>`), `/ag-ui` (`forwardedProps.gapql`), và `omni-utility exec` đều chạy `GAP-QL`. `describe` / SDL docstring / `annotations` xuất schema, enum, ví dụ chạy được, và nhãn trust/approval từ `omni_utility_tools::schemas`.
- **Cedar policies (`configs/policies/{schema.cedarschema,omni-utility.cedar}`)**: kiểm tra `transport_origin`, `tenant`, `scopes`, `trust`, và `sideEffect`; ẩn `omni_utility_net` khỏi caller thiếu `omni-utility:net` / `admin:schema` / `admin:policy` (`INV-05`), và bắt buộc `omni-utility:net` + duyệt hai người (`ApprovalGate`) cho `Execute`/`Mutate` trên `omni_utility_net` (`IRREVERSIBLE`). `omni_utility_gap::approvals` duyệt toàn bộ `pendingApprovals` / `tasks.nodes[*]` tuần tự qua các vòng `decideApproval`.
- **Gateway hardening**: `configs/gap.toml` cho dev (`allow_anonymous = true`, bật `response_cache`, `policy_dir = "policies"`); `configs/gap.prod.toml` cho prod (`allow_anonymous = false`, tắt gợi ý lỗi GraphQL `GQL-063`, hạn chế introspection `GQL-064`, `four_eyes_approval = true`, PQC TLS `hybrid_preferred`, `[limits.cluster_quota]`).
- **Local FS isolation (SEC-C1)**: `omni-utility-gap` luôn thực thi với `allow_fs: false`, chặn đọc file cục bộ qua `/graphql` hay `/mcp`.

## Kiểm tra

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings -A deprecated
cargo fmt -p omni-utility-core -p omni-utility-tools -p omni-utility-agent -p omni-utility-gap -p omni-utility-cli -p omni-utility-server -- --check
python3 scripts/check_plans.py
```

Các test suite hiện có:
- `omni-utility-core`: unit tests registry, category matching, diacritic search, filename sanitization, `ExecuteOptions`.
- `omni-utility-tools`: `contracts`, `coverage`, `robustness`, `security_and_fixes`.
- `omni-utility-agent`: unit tests router, `omni_utility_task` DAG, 20 provider presets, Gemini native / Azure OpenAI / Anthropic / Ollama payload, fallback chain + secret redaction, `LayaDecisionRouter` (`laya_serve`, `laya_candle`), `EmbeddedAgent`, `System1` (`MEM_CACHE`, SEC-H2).
- `omni-utility-gap`: unit tests, `ngc_conformance` (13/13 `gap-conformance` NGC kit), `gateway_e2e` (`EmbeddedGateway` E2E).
- `omni-utility-cli`: `cli_integration` (`list`, `describe`, `providers`, `run`, `batch`, `ask` + mock Ollama/Laya fallback, `system1 decide`, `doctor` 12 checks, SEC-C3, `--stdin`, `exec`).

> Không dùng `cargo fmt --all` để tránh chạm vào `../GraphProtocol` nếu chạy nhầm ngoài phạm vi. `-A deprecated` chỉ để bỏ qua cảnh báo từ dependency ngoài.

## Cấu trúc

```text
crates/omni-utility-core/      types + registry 522 tool + sanitize_filename + search_tools
crates/omni-utility-tools/     10 dispatch modules + 2 helpers (common.rs, crypto.rs) + qr_pro.rs + tests
crates/omni-utility-gap/       12 sharded branches + OmniUtilityConnector + ArtifactStore + A2A + Decide + Gateway
crates/omni-utility-agent/     5 meta-tools (omni_utility_task DAG) + EmbeddedAgent + 20 provider presets + System1 + Laya S1
crates/omni-utility-cli/       binary `omni-utility` (list/describe/providers/run/batch/ask/system1/doctor/exec/mcp/ngc/hub)
crates/omni-utility-server/    binary `omni-utility-server` (multi-mode GAP server; default ipc/cua/federation-peer/s1)
configs/                gap.toml (dev), gap.prod.toml (prod), providers.example.toml, policies/ (Cedar schema + rules)
flake.nix               Nix Flake (packages, apps, devShells, overlays, nixosModules) + flake.lock
nix/                    package.nix (buildRustPackage) và module.nix (NixOS systemd service)
site/                   static GitHub Pages site (522-tool explorer, DESIGN.md, llms.txt, 4 PNG assets)
.github/                workflows/{ci,pages,release}.yml + release.yml categorized notes
docs/plans/             master + category + tool + engine plans
docs/registry/          inventory JSON
```

## Giới hạn đã biết

- `redact-pdf` xoá nội dung text trong content stream trước khi vẽ khối che; PDF mã hoá hoặc dùng Form XObject chưa hỗ trợ sẽ trả `UNSUPPORTED_FORMAT` thay vì che giả.
- Tool ghi âm/quay màn hình/webcam cần client gửi PCM/frame; native không tự mở thiết bị.
- Tách frame video cần client gửi `frames` hoặc bật ffmpeg; xem plan media.
- Render PDF cần `libpdfium` (`OMNI_UTILITY_PDFIUM`); text extraction dùng `pdf-extract` với fallback `lopdf`.

> Ghi chú mã hóa PDF: các tool mã hóa/giải mã PDF trong `crates/omni-utility-tools/src/pdf/crypto.rs` đã hỗ trợ chuẩn **ISO 32000-2 AES-256 (V5/R6)** cùng **AES-128** và **RC4-128** (không còn giới hạn RC4-128).

Chi tiết, quyết định và test cho từng tool: [`docs/plans/00-master-plan.md`](docs/plans/00-master-plan.md).

## Giấy phép

Phát hành theo **Apache License 2.0** — xem [`LICENSE`](LICENSE). Được thiết kế và phát triển bởi **Infinite Agent Labs**.
