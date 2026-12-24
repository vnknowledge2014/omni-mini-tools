# Coverage

Sinh từ registry 522 tool. Mỗi slug có handler và ít nhất một test route.

| Danh mục chính | Số tool | Handler |
|---|---:|---:|
| `lap-trinh` | 107 | 100% |
| `hinh-anh` | 96 | 100% |
| `tien-ich` | 82 | 100% |
| `pdf` | 59 | 100% |
| `van-ban` | 50 | 100% |
| `du-lieu` | 38 | 100% |
| `thiet-ke` | 23 | 100% |
| `kinh-doanh` | 21 | 100% |
| `mang-xa-hoi` | 16 | 100% |
| `tep` | 12 | 100% |
| `da-phuong-tien` | 11 | 100% |
| `bao-mat` | 7 | 100% |

**Tổng: 522 tool.**

Ghi chú: “Handler” nghĩa là `omni_utility_tools::execute` không trả `NOT_FOUND` khi gọi với input rỗng (test `coverage.rs`). Selftest (mốc 521 tool `2026-12-23`): **521/521 PASS** với input mẫu, **248** artifact, **0** lỗi nội bộ/panic với input rỗng `{}` (`154` chấp nhận OK, `367` từ chối đúng mã lỗi). Chi tiết: [`../reports/521-tool-selftest.md`](../reports/521-tool-selftest.md). Công cụ thứ 522 (`tao-ma-qr-chuyen-nghiep`) được xác minh qua `qr_pro` (8 unit test), `contracts::pro_qr_contract`, `security_and_fixes::pro_qr_enforces_sec_c1_allow_fs_on_logo_path`, và smoke test release 6 định dạng + giải mã lại bằng `quet-ma-qr`.
