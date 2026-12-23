# Tính hoa hồng (`tinh-hoa-hong`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Kinh doanh](../../categories/kinh-doanh.md) (`kinh-doanh`)
- **GAP field:** `tinh_hoa_hong`
- **Mô tả:** Công cụ Tính hoa hồng (Kinh doanh) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run tinh-hoa-hong`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe tinh-hoa-hong
omni-utility run tinh-hoa-hong --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `tinh-hoa-hong`.
2. Thực thi bằng lệnh `omni-utility run tinh-hoa-hong --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Tính hoa hồng có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run tinh-hoa-hong --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
