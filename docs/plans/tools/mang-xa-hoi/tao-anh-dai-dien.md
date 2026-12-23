# Tạo ảnh đại diện (`tao-anh-dai-dien`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [mang-xa-hoi](../../categories/mang-xa-hoi.md) (`mang-xa-hoi`)
- **GAP field:** `tao_anh_dai_dien`
- **Mô tả:** Công cụ Tạo ảnh đại diện (mang-xa-hoi) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run tao-anh-dai-dien`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe tao-anh-dai-dien
omni-utility run tao-anh-dai-dien --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `tao-anh-dai-dien`.
2. Thực thi bằng lệnh `omni-utility run tao-anh-dai-dien --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Tạo ảnh đại diện có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run tao-anh-dai-dien --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
