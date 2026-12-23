# Ollama local/cloud + System-1

Cập nhật: 2026-12-15.

## Model

| Vai trò | Model | Endpoint mặc định |
|---|---|---|
| Agent System-2 | `gemma4:31b-cloud` | `http://127.0.0.1:11434` (local daemon) hoặc `https://ollama.com` |
| System-1 embeddings | `embeddinggemma-2:740m` | `http://127.0.0.1:11434` (hoặc `openai_compatible` `/v1/embeddings`) |

Đã kiểm tra trực tiếp:

```text
local  /api/chat  gemma4:31b-cloud -> OK
cloud  /api/chat  gemma4:31b-cloud -> CLOUD_OK
embed  embeddinggemma-2:740m -> 768 chiều
```

## Provider (System-2)

`ProviderConfig::from_env` + `ProviderKind`:

| Kind | Base URL | Model mặc định | Key |
|---|---|---|---|
| `ollama` (`OllamaLocal`) | `OMNI_UTILITY_OLLAMA_URL` / `http://127.0.0.1:11434` | `OMNI_UTILITY_OLLAMA_MODEL` / `gemma4:31b-cloud` | `OMNI_UTILITY_OLLAMA_API_KEY` |
| `ollama-cloud` (`OllamaCloud`) | `OMNI_UTILITY_OLLAMA_CLOUD_URL` / `https://ollama.com` | `OMNI_UTILITY_OLLAMA_CLOUD_MODEL` / `gemma4:31b-cloud` | `OMNI_UTILITY_OLLAMA_CLOUD_API_KEY` / `OLLAMA_API_KEY` |
| `openai` (`OpenAi`) | `OMNI_UTILITY_OPENAI_BASE_URL` / `https://api.openai.com/v1` | `OMNI_UTILITY_OPENAI_MODEL` / `gpt-4.1-mini` | `OMNI_UTILITY_OPENAI_API_KEY` |
| `anthropic` (`Anthropic`) | `OMNI_UTILITY_ANTHROPIC_BASE_URL` / `https://api.anthropic.com/v1` | `OMNI_UTILITY_ANTHROPIC_MODEL` / `claude-sonnet-4-5` | `OMNI_UTILITY_ANTHROPIC_API_KEY` |

Chi tiết giao thức & hiệu năng trong `crates/omni-utility-agent/src/lib.rs`:

- **Shared HTTP pool (`LazyLock<reqwest::Client>`)**: dùng chung `LLM_HTTP_CLIENT` và `LLM_LOOPBACK_CLIENT` (`.no_proxy()` cho `localhost`/loopback IP), timeout `90s`, không cấp phát `Client` mới mỗi lượt gọi.
- **Ollama vs OpenAI `tool_calls` (`build_openai_payload`)**: `ProviderKind::OllamaLocal | ProviderKind::OllamaCloud` gửi `function.arguments` dạng **JSON object** (cùng `options: { num_predict: 512, temperature: 0 }`); `ProviderKind::OpenAi` serialize `function.arguments` dạng JSON string.
- **Anthropic multi-turn tool calling (`build_anthropic_payload`)**: serialize các assistant `tool_calls` thành `tool_use` blocks và gom các `role = "tool"` liên tiếp thành mảng `tool_result` blocks trong lượt `user`.
- **`omni-utility ask`**: tái sử dụng một `tokio::runtime::Runtime` duy nhất, tôn trọng `--provider`, `--model`, `--out <dir>` (ghi artifact an toàn qua `write_artifacts`), dùng ngưỡng từ `System1Config::from_env().threshold` (mặc định `omni_utility_core::DEFAULT_SYSTEM1_THRESHOLD = 0.75`), và thực thi với `ExecuteOptions::local_cli()`.

```bash
omni-utility ask --provider ollama '...'
omni-utility ask --provider ollama-cloud --model gemma4:31b-cloud '...'
omni-utility ask --out /tmp/out 'tạo qr: https://example.com'
```

## System-1 & `gap-models` Alignment

`crates/omni-utility-agent/src/system1.rs`:

- **Lexical router trước** (`omni_utility_agent::route`, miễn phí, `< 5 ms`): 29 rule VI/EN (các từ khoá đơn trùng biên từ như `uuid`, `qr`, `bmi`, `jwt`, `hash`, `regex`, `lorem`, `camel`, `snake`, `slug`, `base64`, `json`, `password` đạt score `>= 0.78 >= 0.75` để direct-execute được; `extract_input` giữ nguyên `https://...` không cắt nhầm dấu `:`).
- **Bảo toàn chống prompt injection (SEC-H2)**: `System1::route` kiểm tra `is_prompt_injection(query) || lexical.reason == "prompt injection suspected"` **trước** ngưỡng `threshold` và **trước** embedding lookup. Truy vấn nghi injection luôn trả `slug: None, confidence: 0.0` và tuyệt đối không rơi vào semantic fallback ngay cả khi cache đã được build.
- **Đồng bộ `gap-models`**:
  - Dùng `gap_models::postprocess::l2_normalize` để kiểm tra vector hữu hạn, khác vector 0, và L2-normalize toàn bộ embedding trả về từ provider.
  - Dùng `gap_models::http_providers::MAX_HTTP_BATCH_SIZE` để kẹp `OMNI_UTILITY_SYSTEM1_BATCH_SIZE` (`1..=MAX_HTTP_BATCH_SIZE`, mặc định `1` để tránh chậm/lỗi trên `embeddinggemma-2:740m` local).
  - Hỗ trợ `System1Provider` qua `OMNI_UTILITY_SYSTEM1_PROVIDER`: `ollama` (mặc định, `POST .../api/embed`) hoặc `openai_compatible` (`POST .../v1/embeddings` với `encoding_format: "float"`).
  - Dùng `LazyLock<reqwest::Client>` (`EMBED_HTTP_CLIENT` / `EMBED_LOOPBACK_CLIENT` với `.no_proxy()`, timeout `120s`).
- **Cache hai tầng (`MEM_CACHE` + đĩa)**:
  - File cache: `~/.cache/omni-utility/tool_embeddings.json` (521 vector, lưu `model` + danh sách `items`).
  - Cache trong bộ nhớ tiến trình: `static MEM_CACHE: LazyLock<Mutex<Option<(PathBuf, Option<SystemTime>, EmbeddingCache)>>>` theo khoá `(cache_path, mtime)`, kiểm tra `cache.model == self.config.model` và `cache.items.len() == omni_utility_core::len()`. Nếu file bị xoá hoặc đổi `mtime`, `MEM_CACHE` tự vô hiệu hoá — không còn đọc và parse JSON hai lần mỗi lượt `System1::route()`.
- Không auto-build khi thiếu cache (`OMNI_UTILITY_SYSTEM1_AUTO_BUILD=0`) để tránh treo CLI.
- Phía GAP gateway cũng cấu hình được `[embeddings]` (5 dialect trong `gap-models`) và cung cấp `Query.gap.decide` không sinh token (`OmniUtilityDecisionService`, xem [`02-gap-integration.md`](02-gap-integration.md)).

```bash
omni-utility system1 status
omni-utility system1 build      # 521 tool, batch theo OMNI_UTILITY_SYSTEM1_BATCH_SIZE (mặc định 1)
omni-utility system1 route '...'
```

Env:

```bash
OMNI_UTILITY_SYSTEM1_PROVIDER=ollama          # hoặc openai_compatible
OMNI_UTILITY_SYSTEM1_BASE_URL=http://127.0.0.1:11434
OMNI_UTILITY_SYSTEM1_EMBED_MODEL=embeddinggemma-2:740m
OMNI_UTILITY_SYSTEM1_BATCH_SIZE=1             # 1..=gap_models::http_providers::MAX_HTTP_BATCH_SIZE
OMNI_UTILITY_SYSTEM1_API_KEY=...              # chỉ gửi khi endpoint cần bearer auth
OMNI_UTILITY_SYSTEM1_THRESHOLD=0.75           # mặc định omni_utility_core::DEFAULT_SYSTEM1_THRESHOLD
OMNI_UTILITY_SYSTEM1_CACHE=~/.cache/omni-utility/tool_embeddings.json
OMNI_UTILITY_SYSTEM1_EMBED=1                  # đặt 0 để tắt embedding fallback
OMNI_UTILITY_SYSTEM1_AUTO_BUILD=0             # đặt 1 để tự build cache khi miss
```

Key #1 đã được thử với Ollama cloud `/api/embed` và bị `unauthorized`; vì vậy System-1 mặc định dùng Ollama local cho embedding. Key vẫn được cấu hình để dùng với base URL hoặc `openai_compatible` endpoint khác nếu có.

## Lưu key

`~/.omni-utility/env` (mode `600`), ngoài repo:

```text
OMNI_UTILITY_OLLAMA_CLOUD_API_KEY=...
OMNI_UTILITY_SYSTEM1_API_KEY=...
```

CLI tự đọc file này khi khởi động (`load_env_file` trim cả `key.trim()` và `value.trim()`, bỏ dấu nháy bao ngoài, không ghi đè biến môi trường đã đặt sẵn, và không ghi log giá trị).
