# Reports — Omni Utility (Infinite Agent Labs)

Báo cáo tự kiểm tra toàn bộ 521 công cụ bằng `scripts/run_all_tools.py`:

- [`521-tool-selftest.md`](521-tool-selftest.md) — báo cáo chi tiết từng công cụ.
- [`521-tool-selftest.json`](521-tool-selftest.json) — dữ liệu JSON máy đọc.
- [`521-tool-selftest.csv`](521-tool-selftest.csv) — bảng CSV tổng hợp.

Phương pháp:

1. Mỗi công cụ chạy 2 lượt: input mẫu tổng hợp và input rỗng `{}`.
2. Fixture tự sinh trong runtime: PNG, PDF tối giản, WAV, GIF, ZIP, QR, container `OMNIUENC` v1, DOCX/PPTX, font OFL.
3. Thực thi qua `target/debug/omni-utility run --in ... --out ...`.
4. Phân loại: `PASS` / `NEEDS_INPUT` / `UNSUPPORTED` / `FAIL` / `TIMEOUT`.
