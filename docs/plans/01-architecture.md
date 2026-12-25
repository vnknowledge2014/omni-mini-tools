# Kiến trúc kỹ thuật

## 1. Nguyên tắc

- **Một registry, một dispatcher.** Không có 521 binary; mọi tool là một operation trong `omni-utility-core`, được expose qua CLI/HTTP/GAP.
- **Native trước, process sau.** Ưu tiên crate Rust. Chỉ gọi chương trình ngoài khi định dạng không thể xử lý native và plan của tool ghi rõ (ví dụ codec video cụ thể); mặc định không.
- **Không I/O ẩn.** Handler chỉ đọc input JSON và artifact đầu vào; không đọc file hệ thống trừ khi input là đường dẫn và tool được đánh dấu `fs`.
- **Bounded.** Mọi input text/file có giới hạn kích thước; mọi output có giới hạn; lỗi rõ thay vì OOM.
- **Deterministic.** Cùng input → cùng output, trừ timestamp do input chỉ định. Không random ẩn; tool random nhận `seed`.

## 2. Crate

### `omni-utility-core`

```text
src/
  lib.rs
  artifact.rs      Artifact { filename, mime, bytes, meta }
  error.rs         ToolError { code, message, field, hint }
  registry.rs      include registry JSON; ToolMeta, Category
  schema.rs        ToolSchema { input, output, examples }
  engine.rs        execute(slug, &Value) -> ToolOutput
  limits.rs
```

- `registry.json` được `include_str!` và parse **một lần** bằng `OnceLock`.
- `ToolMeta`: slug, name, description, primary_category, categories, steps, faq, input schema id, output kind, flags (`fs`, `network`, `artifact`).
- `execute` match slug → module handler. Compiler buộc mọi nhánh trả `Result`; một test duyệt registry đảm bảo **không slug nào rơi vào nhánh mặc định**.

### `omni-utility-tools`

```text
src/
  lib.rs
  text/        # 50 slug
  data/        # 38
  dev/         # 107
  util/        # 82 (gồm QR, VietQR, calculator)
  design/      # 23
  business/    # 20
  social/      # 16
  file/        # 12
  security/    # 7
  image/       # 96
  pdf/         # 59
  media/       # 11
  common/      # text normalize, number parse/format vi-VN, html escape, mime
```

Mỗi module có `pub fn run(slug: &str, input: &Value) -> Result<ToolOutput>`; match nội bộ theo slug. Các engine nhiều mode dùng chung hàm lõi, nhánh slug chỉ chọn mode.

### `omni-utility-gap`

- `connector.rs`: `impl gap_ngc_sdk::connector::Connector for OmniUtilityConnector`.
- `sdl.rs`: sinh SDL từ registry, cache `OnceLock<String>`.
- `ops.rs`: ánh xạ field GraphQL ↔ slug, validate args.
- `grpc.rs`: `gap_ngc_sdk::grpc::serve_tcp`.
- `http.rs`: facade `/graphql`, `/mcp`, `/healthz`, `/readyz`, `/.well-known/agent-card.json`.
- `auth.rs`: API key hash BLAKE3, tenant/scope tối thiểu; mặc định chỉ loopback.

### `omni-utility-agent`

- `meta.rs`: 5 meta-tool.
- `router.rs`: System-1 tiếng Việt/Anh.
- `providers/{ollama,openai,anthropic}.rs`.
- `loop.rs`: ReAct tối đa 8 vòng, cắt context theo token budget, chống prompt injection từ mô tả tool.
- `memory.rs`: không bắt buộc; lưu lịch sử trong file JSONL nếu bật.

### `omni-utility-cli`

```text
omni-utility list [--category X] [--json]
omni-utility describe <slug> [--json]
omni-utility run <slug> --input '<json>' [--in file.json] [--out DIR] [--base64]
omni-utility batch --file calls.json
omni-utility ask "<câu hỏi>" [--provider ...] [--json]
```

Gateway là binary riêng:

```bash
omni-utility-server [config.toml]
```

### `omni-utility-server`

Một binary duy nhất mở:
- HTTP facade (`/graphql`, `/mcp`, `/healthz`, `/readyz`, `/metrics`, agent card).
- GAP gRPC connector (tuỳ chọn, cùng process).
- Graceful shutdown, request-id, JSON log.

## 3. Luồng xử lý

```mermaid
sequenceDiagram
  participant C as Client/Agent
  participant S as omni-utility-server
  participant R as Registry
  participant T as Tool handler
  participant A as Artifact store
  C->>S: POST /graphql?op=slug {input}
  S->>R: lookup(slug) + schema validate
  R-->>S: ToolMeta
  S->>T: run(input)
  T-->>S: ToolOutput {json, artifacts}
  S->>A: ghi artifact tạm (nếu có)
  S-->>C: JSON + artifact URLs (+ inline base64 nếu được yêu cầu)
```

## 4. Hợp đồng input/output

### 4.1. Chung

```json
{
  "input": { "...": "..." },
  "options": {
    "locale": "vi-VN",
    "base64": false,
    "max_output_bytes": 10485760
  }
}
```

- `options.locale` chỉ ảnh hưởng định dạng số/ngày; mặc định `vi-VN`.
- `options.base64` chỉ dùng cho agent/HTTP; CLI mặc định ghi file.
- Mọi tool trả:

```json
{
  "ok": true,
  "slug": "word-counter",
  "result": { "...": "..." },
  "artifacts": [{"filename":"out.png","mime":"image/png","bytes":1234,"url":"/artifacts/..."}],
  "warnings": [],
  "elapsed_ms": 1
}
```

- Lỗi:

```json
{"ok":false,"slug":"...","error":{"code":"INVALID_ARGUMENT","message":"...","field":"width","hint":"..."}}
```

Mã lỗi chuẩn: `INVALID_ARGUMENT`, `UNSUPPORTED_FORMAT`, `TOO_LARGE`, `LIMIT_EXCEEDED`, `DECODE_ERROR`, `ENCODE_ERROR`, `NOT_FOUND`, `UNSUPPORTED_CODEC`, `INTERNAL`.

### 4.2. Artifact

- `ArtifactStore` là thư mục tạm có TTL 1 giờ, tên `<uuid>/<filename>`, không đoán được.
- HTTP trả `GET /artifacts/<id>/<filename>` với `Content-Type`, `Content-Disposition`, `Cache-Control: private, max-age=3600`.
- GAP trả artifact dưới dạng base64 trong `ToolResult` nếu `inline_artifacts=true`, ngược lại trả URI nội bộ.

## 5. Schema và validation

- Mỗi handler khai báo schema JSON rút gọn (subset: object/string/number/integer/boolean/array/enum, required, min/max, pattern).
- Validate trước khi chạy; lỗi trả `field` để agent tự sửa.
- Không dùng `serde_json::Value` mù trong handler: mỗi handler deserialize sang struct riêng (`#[serde(deny_unknown_fields)]` khi hợp lý) để bắt lỗi sớm.
- Field name giữ nguyên như UI gốc khi đã biết; nếu UI dùng nhãn tiếng Việt, schema có `title` tiếng Việt.

## 6. Giới hạn

| Loại | Giới hạn mặc định |
|---|---|
| Text | 10 MiB / 2 triệu ký tự |
| JSON | 32 MiB, depth 128 |
| CSV | 64 MiB, 1 triệu dòng |
| Ảnh | 100 MP, 256 MiB decode |
| PDF | 500 trang, 512 MiB |
| ZIP | 2 GiB uncompressed, chống zip bomb theo tỉ lệ |
| Audio | 30 phút, 1 GiB |
| Batch | 100 call, tổng output 64 MiB |
| Agent | 8 vòng, 32k token context |

## 7. Hiệu năng

- Parse registry một lần; lookup O(1) bằng `phf` hoặc `BTreeMap` tĩnh.
- Text/JSON dùng `&str`, `Cow`; không clone input.
- Ảnh dùng `image::ImageReader` streaming; resize một lần; xuất theo codec đích.
- PDF dùng `lopdf` cho cấu trúc, `printpdf` cho tạo mới; render cần `pdfium` hoặc `mupdf` — ghi rõ trong plan nếu là dependency hệ thống.
- Không giữ toàn bộ file lớn trong RAM nếu có thể stream; artifact ghi trực tiếp ra file tạm.

## 8. Bảo mật

- Không có network trừ `http-request` (SSRF guard: chặn loopback/private/link-local, chỉ http/https, timeout, giới hạn response).
- Upload không được thực thi; ZIP chống path traversal; PDF không chạy JavaScript.
- HTML output (invoice/markdown) escape theo ngữ cảnh; CSP khi serve preview.
- API key lưu dạng BLAKE3 hash; so sánh constant-time; mặc định bind loopback.
- Không log input nhạy cảm (`password`, `secret`, `key`, nội dung file).

## 9. Cấu trúc test

- `tests/registry.rs`: 521 slug, không trùng, đủ category, schema hợp lệ.
- `tests/contracts/<slug>.rs` hoặc bảng test data-driven: mỗi slug ≥ 3 case.
- `tests/properties.rs`: text/codec round-trip, CSV parse/emit, base64, hash.
- `tests/gap.rs`: connector describe/query/mutate, SDL, error mapping.
- `tests/agent.rs`: router, meta-tool, mock provider.
- `tests/artifacts.rs`: MIME, magic bytes, TTL.

## 10. Thứ tự implement trong code

1. `omni-utility-core` + registry + 10 tool text đơn giản.
2. Text/Data/Dev/Util hoàn chỉnh.
3. Design/Business/Social/File/Security.
4. Image → PDF → Media.
5. GAP → Agent → Server.
6. Contract & verification gate.

Mỗi bước cập nhật [`00-master-plan.md`](00-master-plan.md) mục 9 và chạy test của bước đó.
