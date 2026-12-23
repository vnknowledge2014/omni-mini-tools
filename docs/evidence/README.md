# Evidence & Fixture Workflow — Omni Utility

> A product designed by Infinite Agent Labs.

Mỗi công cụ có thể bổ sung bộ fixture kiểm thử độc lập dưới `docs/evidence/<slug>/`:

```text
case-01.input.json
case-01.expected.json      # hoặc .txt/.bin
case-02...
meta.json                  # ngày tạo, mô tả trường hợp biên, sai khác số học cho phép
```

Quy trình chuẩn:

1. Xác định rõ schema đầu vào/đầu ra và hành vi mong đợi từ mã nguồn Rust trong `crates/omni-utility-tools/`.
2. Chuẩn bị fixture trung lập (< 100 KB), không chứa dữ liệu cá nhân hay nội dung bên thứ ba.
3. Chạy `omni-utility run <slug> --in case-01.input.json --out ./out` và lưu kết quả đối chiếu.
4. Ghi lại kết quả xác minh vào `meta.json`.
