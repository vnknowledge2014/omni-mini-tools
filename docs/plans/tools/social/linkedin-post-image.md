# Ảnh bài đăng LinkedIn (`linkedin-post-image`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Mạng xã hội](../../categories/social.md) (`social`)
- **GAP field:** `linkedin_post_image`
- **Mô tả:** Công cụ Ảnh bài đăng LinkedIn (mang-xa-hoi) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run linkedin-post-image`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe linkedin-post-image
omni-utility run linkedin-post-image --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `linkedin-post-image`.
2. Thực thi bằng lệnh `omni-utility run linkedin-post-image --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Ảnh bài đăng LinkedIn có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run linkedin-post-image --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
