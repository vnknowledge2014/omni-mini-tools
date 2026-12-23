# Tạo dữ liệu giả lập (`tao-du-lieu-gia-lap`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Dữ liệu](../../categories/du-lieu.md) (`du-lieu`)
- **GAP field:** `tao_du_lieu_gia_lap`
- **Mô tả:** Công cụ Tạo dữ liệu giả lập (Dữ liệu) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run tao-du-lieu-gia-lap`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe tao-du-lieu-gia-lap
omni-utility run tao-du-lieu-gia-lap --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `tao-du-lieu-gia-lap`.
2. Thực thi bằng lệnh `omni-utility run tao-du-lieu-gia-lap --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Tạo dữ liệu giả lập có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run tao-du-lieu-gia-lap --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
