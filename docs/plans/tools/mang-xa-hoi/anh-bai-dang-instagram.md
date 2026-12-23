# Ảnh bài đăng Instagram (`anh-bai-dang-instagram`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [mang-xa-hoi](../../categories/mang-xa-hoi.md) (`mang-xa-hoi`)
- **GAP field:** `anh_bai_dang_instagram`
- **Mô tả:** Công cụ Ảnh bài đăng Instagram (mang-xa-hoi) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run anh-bai-dang-instagram`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe anh-bai-dang-instagram
omni-utility run anh-bai-dang-instagram --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `anh-bai-dang-instagram`.
2. Thực thi bằng lệnh `omni-utility run anh-bai-dang-instagram --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Ảnh bài đăng Instagram có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run anh-bai-dang-instagram --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
