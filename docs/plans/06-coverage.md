# Coverage

Sinh từ registry 522 tool. Mỗi slug có handler và ít nhất một test route.

| Danh mục chính | Số tool | Handler |
|---|---:|---:|
| `developer` | 107 | 100% |
| `image` | 96 | 100% |
| `utilities` | 82 | 100% |
| `pdf` | 59 | 100% |
| `text` | 50 | 100% |
| `data` | 38 | 100% |
| `design` | 23 | 100% |
| `business` | 21 | 100% |
| `social` | 16 | 100% |
| `file` | 12 | 100% |
| `media` | 11 | 100% |
| `security` | 7 | 100% |

**Tổng: 522 tool.**

Ghi chú: “Handler” nghĩa là `omni_utility_tools::execute` không trả `NOT_FOUND` hay lỗi thiếu handler (`handler does not support` / `no handler registered`) khi gọi với input rỗng (test `coverage.rs`). Selftest (`2026-12-26`, `target/release/omni-utility`): **522/522 PASS** với input mẫu, **254** artifact, **44.1s** (1,044 lượt gọi), **0** lỗi nội bộ/panic với input rỗng `{}` (`154` chấp nhận OK, `368` từ chối đúng mã lỗi). Chi tiết: [`../reports/522-tool-selftest.md`](../reports/522-tool-selftest.md).
