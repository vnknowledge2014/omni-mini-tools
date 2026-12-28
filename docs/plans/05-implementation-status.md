# Trạng thái thi công

Cập nhật: 2026-12-26 (100% tiếng Anh cho toàn bộ identifier Rust, 522 slug, 12 danh mục, 527 GAP/GraphQL fields, khóa JSON/enum, tên/mô tả/steps/faq catalog, thông điệp CLI/server/agent/GAP và lỗi công cụ; giữ dữ liệu locale tiếng Việt có chủ đích; selftest 522/522 PASS trên nền GAP v2.0.1 `d39280a`).

## 1. Đã hoàn thành

| Hạng mục | Bằng chứng |
|---|---|
| Registry 522 tool | `crates/omni-utility-core/data/tools.json` + `docs/registry/tools.json` đồng bộ (`vietqr` -> `business`, thêm `pro-qr-generator`, 13 tên VI, 9 engine mới); `omni-utility-core` test `registry_has_all_tools` |
| Route 522/522 | `crates/omni-utility-tools/tests/coverage.rs` (2 test), `robustness.rs` (0 panic), `contracts.rs` (8 test, gồm `pro_qr_contract`) |
| Bảo mật & Đại tu toàn diện | `security_and_fixes.rs` (8 test, gồm `pro_qr_enforces_sec_c1_allow_fs_on_logo_path`) + `overhaul_pdf_image.rs`, `overhaul_calc_biz_design.rs`, `overhaul_text_data_dev_file_media.rs` |
| 10 module handler (`crates/omni-utility-tools/src/`) | `business.rs`, `file.rs` + `qr_pro.rs`, `media.rs`, và 7 thư mục module `calc/`, `data/`, `design/`, `dev/`, `image/`, `pdf/`, `text/` cùng `common.rs` (`NotoSans.ttf` + `NotoSansMono.ttf`), `crypto.rs` (`OMNIU1.` + `OMNIUENC` v1) |
| Contract tests độc lập | `data_conversion_and_text_roundtrip_contracts`, `text_transform_codec_extract_and_markdown_contracts`, `dev_formatters_and_minifiers_contracts` (self-contained Rust) |
| GAP v2.0.1 & Gateway (`d39280a`) | 12 sharded Omni Utility branches + tùy chọn `browser`/`computer` `T2` CUA branches + `federation-peer` mặc định (`gap-server/adapter-peer`, declarative `unix`/`stdio`/`ssh` local peers) + `s1` mặc định (`default = ["ipc", "cua", "federation-peer", "s1"]` / `["s1"]` trên CLI) + inbound NGC subgraph modes (`omni-utility ngc --stdio / --uds`, `omni-utility-server --ngc-stdio / --ngc-uds` qua `ngc_serve.rs`, `FED-020`/`021`); `M21` `[engine]` Adaptive Engine, `HardwareProfile` + agent startup telemetry (`s1_compiled`, `s1_router`, `a2a_llm_enabled`, `primary_provider`, `primary_model`), `Redactor` Aho-Corasick/SWAR, Cedar bitsets, `SplitBlockBloomFilter`, SQLite idempotency shield; `M20 r7–r12` hardening fragment bombs, `@skip`/`@include` authz, `submitTask`, MCP/AG-UI/A2A limits; black-box `schemas.rs` (522 tools + 5 meta-ops), Cedar `INV-05` (`omni_utility_net` discovery isolation), `omni_utility_gap::approvals` (multi-approval draining), `OMNI_UTILITY_A2A_LLM=1` opt-in A2A LLM fallback (`allow_fs = false`); `40/40` crate GAP `#![forbid(unsafe_code)]`; `omni-utility-server` (`WorkStealing` + `ThreadPerCore` `SO_REUSEPORT`, dual-stack `--features http3`, `adapters-all`, `full`), `omni-utility doctor` (**10 mục** gồm `branches.peers`, `engine.adaptive`, & `agent.providers`), `providers`, `system1 decide`, `ask` (20 AI providers/gateways + Laya S1 + `--via-gap`), `search`/`decide`/`schema`/`approvals`/`exec --batch`/`--pipelined` (`GAPB` v1) |
| AI Providers & Laya S1 | `omni-utility-agent` hỗ trợ **20 presets** (`ollama`, `ollama-cloud` mặc định `gemma4:31b-cloud`, `openai`, `anthropic`, `gemini` native, `openrouter`, `litellm`, `9router`, `cloudflare`, `vercel`, `azure-openai`, `groq`, `deepseek`, `mistral`, `xai`, `together`, `fireworks`, `vllm`, `lmstudio`, `llamacpp`), fallback chain + `fast_provider` dual-tier (18s timeout + 5m cooldown circuit breaker, cách ly API key cloud) + `[system1]` trong `configs/providers.example.toml` (`api_key_env` only, cấm plaintext secret), `LayaDecisionRouter` (`gap-s1`: `auto`, `ollama` `/api/tags` discovery, `laya_serve`/`vega`, `laya_candle` offline, `jev_lts`, `gemini_decisions`; `NEEDS_LLM=0.50`, `S1_MIN_TOP2_MARGIN=0.25`, conformal abstention, `rerank_candidates`, `probe_live`), `is_complex_for_system1_fast_path`, `can_execute_direct_fast_path`, `[OMNI_RELEVANT_TOOLS]` pre-routed discovery (`INV-05`), `compact_tool_output`, duplicate-failure guard, `EmbeddedAgent` (`runner.rs`) |
| Kiểm thử workspace | `cargo test --workspace` — **203 passed, 0 failed, 0 ignored** (`agent`: 47, `cli`: 1+26, `core`: 7, `gap`: 22+21+3, `server`: 1, `tools`: 50+8+2+2+2+2+1+8) |
| Plan & Tài liệu | 522 tool plan + 12 category + `scripts/check_plans.py` |
| Selftest (2026-12-26) | `scripts/run_all_tools.py` (`target/release/omni-utility`) — **522/522 PASS**, 0 FAIL/NEEDS_INPUT/UNSUPPORTED/TIMEOUT, 254 artifact, 44.1s (1,044 lượt gọi), 0 internal/panic trên `{}` (`154` OK / `368` expected error) — [báo cáo](../reports/522-tool-selftest.md) |

## 2. Lệnh kiểm chứng

```bash
cargo fmt -p omni-utility-core -p omni-utility-tools -p omni-utility-agent -p omni-utility-gap -p omni-utility-cli -p omni-utility-server -- --check
cargo clippy --workspace --all-targets -- -D warnings -A deprecated
cargo test --workspace
python3 scripts/check_plans.py
cargo build -p omni-utility-cli && python3 scripts/run_all_tools.py
```

## 3. Năng lực nổi bật sau đại tu

- **PDF (`pdf/`, 61 tool)**: mã hóa AES-256 (`V=5/R=6`) + AES-128, bỏ mật khẩu mở mặc định cho `restrict-pdf-permissions`, font TrueType tiếng Việt `CIDFontType2` + `ToUnicode` CMap trên các tool tạo/chú thích/ký tên/đóng dấu, dàn trang vector Form XObject (`N-up`, `booklet`, đổi khổ, thêm/cắt lề), tách ảnh `FlateDecode` + `/SMask`, nén ảnh thực, làm phẳng `/Annots` + `/AcroForm` `/AP`, che PII (`email`/`cccd`/`phone`) + hộp đen, `pdf-to-webp` lossy.
- **Image (`image/`, 107 tool)**: giải mã AVIF gốc (`avif-native` / `dav1d` + `ffmpeg`), nén WebP lossy theo `quality` (`webp::Encoder`), nền trắng/tùy chọn khi RGBA→JPEG, `svg-to-png` tải `fontdb()` tiếng Việt, tách nền BFS flood-fill + tách chữ ký trong suốt, 12 bộ lọc film, phác họa chì color-dodge, 8 dạng mù màu Machado 2009 + ΔE Lab, 6 mockup vector `resvg`, chụp ảnh mã nguồn dùng `NotoSansMono.ttf`, `.ico` đa độ phân giải, sprite sheet PNG+CSS+JSON.
- **Calc / Business / Design (`calc/`, 80 + `business.rs`, 10 + `design/`, 30)**: thuế TNCN 2026 (15,5tr/6,2tr, 5 bậc) + chế độ 2025, điện EVN 6 bậc 10/05/2025 + ước tính thiết bị, lãi vay giảm dần, `bill-splitter` mặc định tip `0%`, đọc số 36 chữ số BigInt + `5000!` + Pollard-Rho, đếm ngược Tết âm lịch 2025–2036, 11 nhóm đơn vị gồm `sào`/`mẫu`; 10 mẫu chứng từ PDF vector nhiều trang tách biệt schema; bộ chọn màu 149 tên CSS + OKLCH, `quick-xml` SVG optimize/security, kiểm tra 134 ký tự tiếng Việt trong font, trình làm đẹp/nén CSS an toàn chuỗi.
- **Text / Data / Dev (`text/`, 89 + `data/`, 39 + `dev/`, 66)**: `OMNIU1.` chuẩn web (PBKDF2 600k + NFC + fallback legacy), sắp xếp tiếng Việt, tách SĐT VN `+84`/`02x`/`1800`, 155+ HTML5 entities, che thẻ Luhn + CCCD; `jsonschema` Draft-2020-12, JSONPath đầy đủ, biểu đồ CSV PNG+SVG, 40 trường dữ liệu giả VN/EN; `quick-xml`, SQL tokenizer nhiều dialect, YAML đệ quy, Cron 0–7, P-256/P-384/RSA/Ed25519 + SSH keys, `fancy-regex` lookaround, JS sandbox qua `boa_engine`.
- **File / Media (`file.rs`, 26 gồm `qr_pro.rs` + `media.rs`, 14)**: wordlist passphrase sạch chuẩn EFF + tiếng Việt, container nhị phân `OMNIUENC` v1 khôi phục tên tệp gốc, xóa EXIF bảo toàn ICC cho JPEG/PNG/WebP, 52 ngân hàng VietQR EMVCo CRC-16, studio tạo mã QR chuyên nghiệp offline `pro-qr-generator` (12 preset, 13+ payload, 9 chấm vector gồm `fluid`, 7 viền/nhân mắt, gradient, 18 icon logo + lọc XSS SVG + cổng `allow_fs` + tự nâng EC `H`, 8 khung CTA tiếng Việt UTF-8, xuất SVG/PNG/JPG/WebP/PDF/EPS, chấm WCAG 2.1 + giải mã `rxing`), khử trùng tên khi giải nén ZIP; Symphonia `isomp4` + `mkv`, spectrogram STFT 2D PNG + phổ SVG (`artifacts[0]`), chuyển đổi/cắt/ghép âm thanh và video qua `ffmpeg` có giới hạn thời gian.
- **Thiết bị phần cứng (webcam / micro / màn hình trực tiếp)**: trả lỗi trung thực `UnsupportedFormat` khi không truyền buffer/frame đã ghi sẵn từ phía client.

## 4. Cách chạy smoke

```bash
cargo build --release
./target/release/omni-utility run word-counter --input '{"text":"xin chào"}'
./target/release/omni-utility run vietqr --input '{"bank_code":"VCB","account":"0123456789"}' --out /tmp/omni-utility
./target/release/omni-utility ask 'đếm từ trong: xin chào'
./target/release/omni-utility-server --config configs/gap.toml
```
