# Ký tự ↔ Mã ASCII (`chuyen-ma-ascii`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Lập trình & Dev](../../categories/lap-trinh.md) (`lap-trinh`)
- **GAP field:** `chuyen_ma_ascii`
- **Mô tả:** Công cụ Ký tự ↔ Mã ASCII (Lập trình & Dev) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run chuyen-ma-ascii`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe chuyen-ma-ascii
omni-utility run chuyen-ma-ascii --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `chuyen-ma-ascii`.
2. Thực thi bằng lệnh `omni-utility run chuyen-ma-ascii --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Ký tự ↔ Mã ASCII có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run chuyen-ma-ascii --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
