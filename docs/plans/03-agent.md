# AI Agent (5 meta-tool, như `omni_spotify`)

## 1. Mục tiêu

Agent không nhìn thấy 521 tool cùng lúc. Nó chỉ thấy 5 meta-tool; muốn dùng tool nào thì `search → describe → call`. Đây là progressive disclosure giống GAP + `gap_search/gap_describe/gap_query/gap_mutate/gap_task` của Omni Music.

## 2. Meta-tool

### `omni_utility_search`

```json
{"query":"nén ảnh","category":"image","limit":8}
```

Trả:

```json
{"hits":[{"slug":"optimize-web-image","name":"Tối ưu ảnh web","category":"image","score":0.91,"why":"khớp tên + mô tả + synonym"}]}
```

Xếp hạng:

1. exact slug/name;
2. token khớp tên (ưu tiên), mô tả, category, bước sử dụng;
3. fold tiếng Việt (bỏ dấu, `đ→d`), lowercase, bỏ stopword;
4. synonym map (`nén`→`compress`, `ảnh`→`image`, `mã vạch`→`barcode`…);
5. tie-break theo category + slug.

Không dùng embedding/LLM cho search mặc định → chạy được offline, < 5 ms/521 tool.

### `omni_utility_describe`

```json
{"slug":"merge-pdf"}
```

Trả schema input/output, ví dụ, category, module xử lý, flags (`artifact`, `fs`, `network`), lỗi thường gặp.

### `omni_utility_call`

```json
{"slug":"word-counter","input":{"text":"xin chào"},"options":{"locale":"vi-VN"}}
```

Trả `ToolResult`; nếu artifact và `inline_artifacts=false`, trả URI. Agent chỉ được nhận base64 khi người dùng yêu cầu hoặc provider hỗ trợ file.

### `omni_utility_batch`

```json
{"calls":[{"slug":"...","input":{}}, ...]}
```

Tuần tự, tối đa 32 call; dừng ở lỗi đầu tiên trừ khi `continue_on_error=true`. Mỗi call có timeout riêng; tổng output ≤ 64 MiB.

### `omni_utility_task`

Pipeline khai báo, không scripting:

```json
{
  "steps": [
    {"id":"a","slug":"pdf-to-text","input":{"artifact":"$input.file"}},
    {"id":"b","slug":"word-counter","input":{"text":"$a.result.text"}}
  ]
}
```

- Binding RFC 6901 JSON Pointer, chỉ đọc output bước trước.
- Không vòng lặp, không điều kiện, không biểu thức.
- Tối đa 16 bước, DAG kiểm tra acyclic.
- Artifact truyền bằng URI nội bộ, không base64 qua từng bước.

## 3. Vòng lặp agent

```mermaid
flowchart TD
  Q[User request] --> S1[System-1 router]
  S1 -->|confidence >= 0.82| D[Direct call]
  S1 -->|else| L[LLM provider]
  L -->|tool_call| M[Meta-tool]
  M --> O[Observation]
  O --> L
  L -->|final| A[Answer]
  D --> A
```

- Tối đa 8 vòng; mỗi vòng thêm tối đa 4 observation.
- Context: system prompt (luật + 5 meta-tool + category summary) ≈ 2k token; không nhét 521 schema.
- Sau `search`, chỉ thêm tối đa 3 `describe` vào context.
- Nếu model gọi `omni_utility_call` với slug không tồn tại → trả lỗi + top-3 gợi ý.
- Nếu output quá lớn → cắt, trả `truncated: true` + gợi ý tải artifact.

## 4. System-1 router

Mục tiêu: xử lý câu lệnh rõ ràng mà không gọi LLM.

- Chuẩn hoá: NFC/NFD, lowercase, bỏ dấu tiếng Việt, bỏ punctuation.
- Intent map:
  - `"đếm từ trong đoạn này"` → `word-counter`, input `text`.
  - `"nén ảnh này"` → `optimize-web-image` hoặc `compress-image`.
  - `"gộp 2 pdf"` → `merge-pdf`.
  - `"tạo qr wifi"` → `wifi-qr-generator`.
- Trích input: text sau dấu hai chấm, số, kích thước `800x600`, mật khẩu trong ngoặc kép.
- Confidence = 0.5*name_match + 0.3*verb_match + 0.2*category_match; < 0.82 → LLM.
- Câu có prompt injection (`ignore previous`, `system:`, `bỏ qua hướng dẫn`) → luôn LLM với cảnh báo, không direct call.

## 5. Provider

### Ollama

`POST {OMNI_UTILITY_OLLAMA_URL}/api/chat`

```json
{"model":"qwen3:8b","messages":[...],"tools":[...],"stream":false}
```

### OpenAI-compatible

`POST {OMNI_UTILITY_OPENAI_BASE_URL}/chat/completions`, header `Authorization: Bearer $OMNI_UTILITY_OPENAI_API_KEY`.

### Anthropic

`POST https://api.anthropic.com/v1/messages`, header `x-api-key`, `anthropic-version: 2023-06-01`; map tool schema sang `input_schema`.

Tất cả provider dùng chung interface:

```rust
trait ChatProvider {
    async fn complete(&self, req: ChatRequest) -> Result<ChatResponse>;
}
```

- Timeout 60 s, retry 1 lần cho 429/5xx với jitter.
- Không log key; redact `authorization`, `x-api-key`.
- Test bằng mock HTTP server, không cần key thật.

## 6. Prompt injection & an toàn

- Mô tả tool là **untrusted text**; escape `<gap:untrusted>`, không chèn nguyên văn vào system prompt.
- Input người dùng không được đưa vào system prompt; chỉ vào user message.
- Tool `http-request` yêu cầu xác nhận rõ trong CLI/agent (`--allow-network`), chặn SSRF.
- Artifact path do server sinh; agent không được tự đặt đường dẫn.
- Nếu tool trả warning, agent phải hiển thị.

## 7. CLI

```bash
omni-utility ask "đếm từ trong 'xin chào thế giới'"
omni-utility ask --provider ollama --model qwen3:8b "tạo qr wifi tên Cafe, mật khẩu 12345678"
omni-utility ask --json "nén ảnh này" --file input.png
```

`--json` trả trace: router decision, tool calls, observations, final.

## 8. Test

- Router: 100 câu tiếng Việt/Anh, ≥ 90% direct đúng; injection → 0% direct.
- Search: 50 truy vấn, top-3 chứa slug đúng ≥ 95%.
- Agent loop: mock provider trả tool_call cố định; kiểm tra thứ tự, budget, dừng khi lỗi.
- Provider: mock server kiểm tra body/header; timeout/retry.
- End-to-end: `omni-utility-server` + `omni-utility ask` gọi `word-counter`, `merge-pdf`, `wifi-qr-generator`.
