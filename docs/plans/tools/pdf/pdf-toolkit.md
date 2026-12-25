# Bộ công cụ PDF (`pdf-toolkit`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [PDF](../../categories/pdf.md) (`pdf`)
- **GAP field:** `pdf_toolkit`
- **Mô tả:** Công cụ Bộ công cụ PDF (PDF) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run pdf-toolkit`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe pdf-toolkit
omni-utility run pdf-toolkit --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `pdf-toolkit`.
2. Thực thi bằng lệnh `omni-utility run pdf-toolkit --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Bộ công cụ PDF có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run pdf-toolkit --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
