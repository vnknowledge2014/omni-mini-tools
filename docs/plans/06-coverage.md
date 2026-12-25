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

Ghi chú: “Handler” nghĩa là `omni_utility_tools::execute` không trả `NOT_FOUND` khi gọi với input rỗng (test `coverage.rs`). Selftest (mốc 521 tool `2026-12-23`): **521/521 PASS** với input mẫu, **248** artifact, **0** lỗi nội bộ/panic với input rỗng `{}` (`154` chấp nhận OK, `367` từ chối đúng mã lỗi). Chi tiết: [`../reports/521-tool-selftest.md`](../reports/521-tool-selftest.md). Công cụ thứ 522 (`pro-qr-generator`) được xác minh qua `qr_pro` (8 unit test), `contracts::pro_qr_contract`, `security_and_fixes::pro_qr_enforces_sec_c1_allow_fs_on_logo_path`, và smoke test release 6 định dạng + giải mã lại bằng `qr-barcode-scanner`.
