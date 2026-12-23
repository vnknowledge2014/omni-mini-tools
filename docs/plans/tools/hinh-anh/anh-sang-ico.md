# Chuyển ảnh sang ICO (`anh-sang-ico`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Hình ảnh](../../categories/hinh-anh.md) (`hinh-anh`)
- **GAP field:** `anh_sang_ico`
- **Mô tả:** Công cụ Chuyển ảnh sang ICO (Hình ảnh) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run anh-sang-ico`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe anh-sang-ico
omni-utility run anh-sang-ico --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `anh-sang-ico`.
2. Thực thi bằng lệnh `omni-utility run anh-sang-ico --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Chuyển ảnh sang ICO có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run anh-sang-ico --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
