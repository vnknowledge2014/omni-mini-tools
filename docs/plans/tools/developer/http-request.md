# Gửi request HTTP (`http-request`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Lập trình](../../categories/developer.md) (`developer`)
- **GAP field:** `http_request`
- **Mô tả:** Công cụ Gửi request HTTP (Lập trình & Dev) trong bộ Omni Utility của Infinite Agent Labs. Gửi yêu cầu HTTP/HTTPS ra ngoài (`GET`/`POST`/`PUT`/`PATCH`/`DELETE`/`HEAD`) qua `EgressGuard` và `gap-net` (chặn SSRF tới loopback, IP nội bộ và IMDS; không có tùy chọn `allow_private`). Trên cổng GAP (`omni_utility_net`, `TrustTier::T1`, `IRREVERSIBLE`), thao tác bắt buộc phải có scope `omni-utility:net` và phê duyệt four-eyes qua `ApprovalGate`.

## Cách sử dụng

```bash
omni-utility describe http-request
omni-utility run http-request --input '{"url":"https://example.com","method":"GET"}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) gồm `url`, tùy chọn `method` (`GET`/`POST`/`PUT`/`PATCH`/`DELETE`/`HEAD`), `headers`, `body`, `timeout_secs` (1..=30) và `follow_redirects`/`max_redirects` (0..=3).
2. Thực thi bằng lệnh `omni-utility run http-request --input '{...}'` hoặc gọi mutation `http_request` trên nhánh `omni_utility_net` qua `omni-utility-server` (cần scope `omni-utility:net` và phê duyệt four-eyes `ApprovalGate`).
3. Nhận phản hồi HTTP dưới dạng JSON (mã trạng thái, header, nội dung) sau khi URL được `EgressGuard` + `gap-net` kiểm tra chống SSRF.

## Câu hỏi thường gặp

- **Công cụ Gửi request HTTP có gửi dữ liệu ra máy chủ ngoài không?** Có. Khác với các công cụ xử lý offline, `http-request` gửi yêu cầu HTTP/HTTPS ra máy chủ đích (`GET`/`POST`/`PUT`/`PATCH`/`DELETE`/`HEAD`) thông qua `EgressGuard` và `gap-net`, tự động chặn SSRF tới loopback, mạng nội bộ và IMDS (không hỗ trợ `allow_private`). Trên cổng GAP (`omni_utility_net`, `TrustTier::T1`, `IRREVERSIBLE`), bắt buộc phải có scope `omni-utility:net` tường minh và phê duyệt four-eyes qua `ApprovalGate`.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run http-request --stdin`, `omni-utility batch`, hoặc gọi mutation `http_request` trên nhánh `omni_utility_net` của `omni-utility-server` khi danh tính đã được cấp scope `omni-utility:net` và hoàn tất phê duyệt four-eyes `ApprovalGate`.
