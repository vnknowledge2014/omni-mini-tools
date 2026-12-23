# Master plan — Omni Utility Kit native (Rust + GAP + AI Agent)

> Trạng thái: **kiến trúc & kế hoạch Omni Utility** (A product designed by Infinite Agent Labs). Nguồn sự thật về danh mục: [`docs/registry/tools.json`](../registry/tools.json) (521 tool, đồng bộ với `crates/omni-utility-core/data/tools.json`).

## 1. Mục tiêu

Xây dựng **bộ 521 công cụ Omni Utility** thuần **Rust native**, chạy offline cục bộ (không phụ thuộc trình duyệt hay server bên ngoài), gồm:

1. CLI + HTTP API + artifact nhị phân (ảnh/PDF/ZIP/audio).
2. Một **GAP branch connector** (`gap.ngc.v1.Connector`) để gateway GraphProtocol gọi trực tiếp, có SDL + operation descriptors.
3. **AI Agent** 5 meta-tool (`search / describe / call / batch / task`) chạy với Ollama / OpenAI-compatible / Anthropic.
4. Bộ kiểm thử hợp đồng, bảo mật, robustness và selftest 521 tool tự động.

Không có “stub”, “TODO”, hay handler giả. Tool nào chưa có hành vi thật thì milestone chưa đóng.

## 2. Cấu trúc danh mục Omni Utility

| Hạng mục | Số lượng |
|---|---:|
| Tổng số tool trong registry | 521 |
| Module xử lý trong `omni-utility-tools` | 10 |
| Danh mục hiển thị | 12 |
| Tổng lượt gắn danh mục (tool được gắn nhiều danh mục) | 685 |

Phân bố lượt gắn danh mục:

| Danh mục | Slug | Lượt gắn | Kế hoạch |
|---|---|---:|---|
| Hình ảnh | `hinh-anh` | 99 | [categories/hinh-anh.md](categories/hinh-anh.md) |
| PDF | `pdf` | 61 | [categories/pdf.md](categories/pdf.md) |
| Dữ liệu | `du-lieu` | 40 | [categories/du-lieu.md](categories/du-lieu.md) |
| Lập trình | `lap-trinh` | 137 | [categories/lap-trinh.md](categories/lap-trinh.md) |
| Văn bản | `van-ban` | 70 | [categories/van-ban.md](categories/van-ban.md) |
| Thiết kế | `thiet-ke` | 46 | [categories/thiet-ke.md](categories/thiet-ke.md) |
| File | `tep` | 17 | [categories/tep.md](categories/tep.md) |
| Tiện ích | `tien-ich` | 92 | [categories/tien-ich.md](categories/tien-ich.md) |
| Kinh doanh | `kinh-doanh` | 35 | [categories/kinh-doanh.md](categories/kinh-doanh.md) |
| Mạng xã hội | `mang-xa-hoi` | 33 | [categories/mang-xa-hoi.md](categories/mang-xa-hoi.md) |
| Đa phương tiện | `da-phuong-tien` | 17 | [categories/da-phuong-tien.md](categories/da-phuong-tien.md) |
| Bảo mật | `bao-mat` | 38 | [categories/bao-mat.md](categories/bao-mat.md) |

Mỗi tool có một plan con tại `docs/plans/tools/<danh-mục-chính>/<slug>.md`; 12 danh mục có tổng hợp tại `docs/plans/categories/<danh-mục>.md`.

### 2.1. Thiết kế clean-room & riêng tư

- Registry `docs/registry/tools.json` và `crates/omni-utility-core/data/tools.json` đồng nhất 100%, chỉ chứa metadata sạch do Infinite Agent Labs biên soạn (`name`, `category`, `categories`, `description`, `steps`, `faq`).
- Mọi công cụ chạy cục bộ trong Rust; không gửi dữ liệu người dùng ra ngoài (trừ tool `gui-yeu-cau-http` do người dùng chủ động gọi, được bảo vệ bởi `EgressGuard` + `gap-net`).

### 2.2. Hợp đồng chất lượng

Mỗi tool phải đảm bảo:

- output chính (text/JSON/bytes) chính xác, deterministic với `OpKind::Query`, và round-trip sạch;
- lỗi/validate trả đúng `ErrorCode`, thông báo tiếng Việt rõ ràng, exit code chuẩn;
- artifact đúng MIME, kích thước, chiều, bit depth/alpha, font fallback (`NotoSans.ttf` / `NotoSansMono.ttf`);
- không có dữ liệu hay tài sản bên thứ ba.

## 3. Kiến trúc đích

```mermaid
flowchart LR
  U[CLI omni-utility] --> E[Omni Utility Engine]
  W[HTTP /graphql /mcp] --> E
  A[AI Agent 5 meta-tools] --> E
  E --> R[Registry 521 tool]
  E --> T[Tool handlers theo 12 module]
  T --> L[Shared primitives: text, codec, image, pdf, media, crypto]
  G[GraphProtocol gateway] -->|gap.ngc.v1 gRPC| C[Omni Utility GAP Connector]
  C --> E
  A -->|Ollama / OpenAI / Anthropic| M[LLM provider]
```

### 3.1. Workspace

```text
crates/
  omni-utility-core/      # types, Tool trait, registry, schema, artifact, lỗi chuẩn
  omni-utility-tools/     # 12 module theo danh mục + dispatch 521 slug
  omni-utility-gap/       # Connector impl, SDL, gRPC server, HTTP/MCP facade
  omni-utility-agent/     # 5 meta-tools, System-1 router, provider clients
  omni-utility-cli/       # binary `omni-utility`
  omni-utility-server/    # binary `omni-utility-server` (HTTP + GAP)
```

Phụ thuộc một chiều: `core ← tools ← gap/agent ← cli/server`. Không có vòng.

### 3.2. Hợp đồng tool

```rust
pub struct ToolRequest { pub input: serde_json::Value }
pub struct ToolOutput {
    pub json: serde_json::Value,
    pub artifacts: Vec<Artifact>, // bytes + mime + filename
    pub warnings: Vec<String>,
}
pub trait Tool: Send + Sync {
    const SLUG: &'static str;
    fn schema() -> &'static ToolSchema;
    fn run(&self, input: &serde_json::Value) -> Result<ToolOutput, ToolError>;
}
```

- Mọi handler **stateless** trừ timer/recorder: các tool đó trả *kế hoạch* hoặc *artifact đã render*, không giữ session ẩn.
- Input luôn là JSON object với schema rõ ràng (ví dụ `text`, `mode`, `width`, `height`).
- Artifact không base64 mặc định; CLI ghi file, HTTP trả multipart/JSON tuỳ `Accept`. Có `--base64` cho agent.

### 3.3. GAP

- Một branch `omni-utility`, `protocol = "grpc"` hoặc in-process `Connector`.
- 521 operation + 5 meta-operation; `TrustTier::T0` (thuần tính toán, không side effect ngoài artifact).
- `describe()` trả SDL rút gọn: mỗi tool là một field nhận `input: JSON`, trả `ToolResult`; kèm `MetaSummary` và `Example`.
- `query` chạy tool; `mutate` dùng cho tool tạo artifact (vẫn deterministic) và trả `MutationOutcome`.
- Progressive disclosure: agent chỉ thấy 5 meta-tool; SDL đầy đủ chỉ tải khi `describe`/`search`.
- Tương thích wire với GraphProtocol `v1.2a`; không tự định nghĩa protocol mới.

### 3.4. AI Agent

5 meta-tool, cùng tên với `omni_spotify`:

| Meta-tool | Chức năng |
|---|---|
| `omni_utility_search` | tìm tool theo từ khoá tiếng Việt/Anh, lọc danh mục, trả top-k kèm mô tả |
| `omni_utility_describe` | schema + ví dụ + endpoint của một slug |
| `omni_utility_call` | chạy một tool với JSON args, trả JSON/artifact |
| `omni_utility_batch` | chạy nhiều call tuần tự có giới hạn, dừng lỗi đầu tiên |
| `omni_utility_task` | pipeline khai báo (DAG nhỏ) cho chuỗi tool, không scripting |

Provider: Ollama `/api/chat`, OpenAI-compatible `/v1/chat/completions`, Anthropic `/v1/messages`. Không lưu key; đọc env `OMNI_UTILITY_OLLAMA_URL`, `OMNI_UTILITY_OPENAI_*`, `OMNI_UTILITY_ANTHROPIC_*`.
System-1 router: chuẩn hoá dấu tiếng Việt, khớp slug/tên/danh mục, chạy trực tiếp khi confidence cao; ngược lại gọi LLM.

## 4. Phương pháp triển khai & kiểm soát chất lượng

Mỗi module/tool tuân theo 3 cổng:

1. **Thiết kế hợp đồng (contract)**: định nghĩa rõ input JSON, output JSON/artifact, giới hạn byte, và mã lỗi `ErrorCode`.
2. **Cài đặt Rust native (`#![forbid(unsafe_code)]`)**: tái sử dụng helper trong `common.rs`/`crypto.rs`, không stub, không fake output.
3. **Kiểm chứng tự động**: `cargo fmt` (scoped `-p omni-utility-*`), `cargo clippy --workspace --all-targets -- -D warnings -A deprecated`, `cargo test --workspace`, và `python3 scripts/run_all_tools.py`.

## 5. Lộ trình

| Phase | Nội dung | Điều kiện thoát |
|---|---|---|
| P0 | Scaffold workspace, registry, schema, artifact, CLI `list/describe/run` | 521 slug load được; `omni-utility list` đúng 521; test registry |
| P1 | Nền tảng text/data/dev/util | 100% tool 4 nhóm này chạy; property tests; docs cập nhật |
| P2 | Design/business/social/file/security | 100% nhóm này; artifact HTML/PDF/ZIP |
| P3 | Image | 107 tool; contract/pixel/hash tests với tolerance ghi rõ |
| P4 | PDF | 61 tool; trang, metadata, mã hoá, render |
| P5 | Media | 17 tool; WAV/GIF/ảnh; video/audio phức tạp dùng crate native hoặc lỗi rõ nếu codec không hỗ trợ |
| P6 | GAP connector + server + MCP | `describe/query/mutate` chạy qua gap-ngc-sdk; test in-process + gRPC |
| P7 | AI Agent | 5 meta-tool; test deterministic router; test provider bằng mock HTTP |
| P8 | Verification gate toàn bộ | 521/521 tool pass selftest; `cargo test --workspace`; báo cáo coverage |

Thứ tự trong từng nhóm ưu tiên tool không phụ thuộc file → tool có file → tool có artifact.

## 6. Tiêu chí hoàn thành

- [ ] `omni-utility list --json` trả đúng 521 slug, 12 danh mục, 0 slug thiếu.
- [ ] Mỗi slug có handler thật, schema, ít nhất 3 test (happy path + 2 biên) và 1 test lỗi.
- [ ] `omni-utility run <slug> --input ...` chạy không cần mạng.
- [ ] `cargo test --workspace` xanh; `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] GAP `describe` trả 521 operation; `query` chạy được 521 slug qua connector.
- [ ] `/mcp` liệt kê 5 meta-tool + `omni_utility_call`; `/.well-known/agent-card.json` hợp lệ.
- [ ] Agent chạy được với mock provider và với Ollama local nếu có.

## 7. Rủi ro và biện pháp

| Rủi ro | Ảnh hưởng | Biện pháp |
|---|---|---|
| Khác biệt hành vi biên | sai hợp đồng | viết contract test rõ ràng cho happy path, Unicode, biên, và lỗi |
| Font/PDF/ảnh khác môi trường | sai byte | cố định font bundle, ghi tolerance, so sánh perceptual hash |
| Codec video/audio ngoài Rust | không native | dùng crate thuần Rust nếu có; nếu không, trả `UNSUPPORTED_CODEC` rõ ràng và ghi trong plan tool |
| 521 tool quá rộng | trễ | chia module theo engine, shared primitive, gate theo nhóm |
| GAP API thay đổi | vỡ build | pin path + version, test connector in-process |
| LLM không có key | agent không chạy | mock provider + deterministic router mặc định |

## 8. Liên kết

- Inventory: [`../registry/tools.json`](../registry/tools.json)
- Kiến trúc chi tiết: [`01-architecture.md`](01-architecture.md)
- GAP: [`02-gap-integration.md`](02-gap-integration.md)
- Agent: [`03-agent.md`](03-agent.md)
- Kiểm thử: [`04-verification.md`](04-verification.md)
- Trạng thái: [`05-implementation-status.md`](05-implementation-status.md) · [`06-coverage.md`](06-coverage.md)
- GAP pin: [`23-gap-v2.0.1.md`](23-gap-v2.0.1.md) (trước đó: [`22-gap-v1.5.1.md`](22-gap-v1.5.1.md), [`21-gap-v1.5.0.md`](21-gap-v1.5.0.md), [`20-gap-v1.4.1.md`](20-gap-v1.4.1.md), [`19-gap-v1.4.0.md`](19-gap-v1.4.0.md), [`07-gap-v1.3.0.md`](07-gap-v1.3.0.md))
- Ollama/System-1: [`08-ollama-system1.md`](08-ollama-system1.md)
- Omni Utility — A product designed by Infinite Agent Labs.
- Danh mục: [`categories/`](categories/)
- Tool: [`tools/`](tools/)

## 9. Trạng thái thi công

Xem [`05-implementation-status.md`](05-implementation-status.md) và [`06-coverage.md`](06-coverage.md).

Tóm tắt 2026-12-06:

- Registry 521/521, route 521/521 (`coverage.rs`).
- 12 module handler; artifact ảnh/PDF/ZIP/WAV/GIF/QR.
- GAP connector 526 operation; gateway `omni-utility-server` chạy `gap-server` thật; `/graphql`, `/mcp` đã probe.
- Agent 5 meta-tool + router + provider.
- Còn nợ: mở rộng fixture chuyên sâu trong `tests/fixtures/` cho từng nhóm; PDF AES-256; video decoder nâng cao; booklet phức tạp.
