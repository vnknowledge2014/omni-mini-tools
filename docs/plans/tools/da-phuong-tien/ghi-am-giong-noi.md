# Ghi âm giọng nói (`ghi-am-giong-noi`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [da-phuong-tien](../../categories/da-phuong-tien.md) (`da-phuong-tien`)
- **GAP field:** `ghi_am_giong_noi`
- **Mô tả:** Công cụ Ghi âm giọng nói (da-phuong-tien) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run ghi-am-giong-noi`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe ghi-am-giong-noi
omni-utility run ghi-am-giong-noi --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `ghi-am-giong-noi`.
2. Thực thi bằng lệnh `omni-utility run ghi-am-giong-noi --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Ghi âm giọng nói có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run ghi-am-giong-noi --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
