# Chèn chữ vào ảnh (`add-text-to-image`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Hình ảnh](../../categories/image.md) (`image`)
- **GAP field:** `add_text_to_image`
- **Mô tả:** Công cụ Chèn chữ vào ảnh (Hình ảnh) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run add-text-to-image`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe add-text-to-image
omni-utility run add-text-to-image --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `add-text-to-image`.
2. Thực thi bằng lệnh `omni-utility run add-text-to-image --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Chèn chữ vào ảnh có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run add-text-to-image --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
