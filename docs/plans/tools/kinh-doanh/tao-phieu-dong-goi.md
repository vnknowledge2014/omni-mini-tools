# Tạo phiếu đóng gói (`tao-phieu-dong-goi`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Kinh doanh](../../categories/kinh-doanh.md) (`kinh-doanh`)
- **GAP field:** `tao_phieu_dong_goi`
- **Mô tả:** Công cụ Tạo phiếu đóng gói (Kinh doanh) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run tao-phieu-dong-goi`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe tao-phieu-dong-goi
omni-utility run tao-phieu-dong-goi --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `tao-phieu-dong-goi`.
2. Thực thi bằng lệnh `omni-utility run tao-phieu-dong-goi --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Tạo phiếu đóng gói có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run tao-phieu-dong-goi --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
