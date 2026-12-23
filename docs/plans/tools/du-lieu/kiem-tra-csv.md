# Kiểm tra lỗi CSV (`kiem-tra-csv`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Dữ liệu](../../categories/du-lieu.md) (`du-lieu`)
- **GAP field:** `kiem_tra_csv`
- **Mô tả:** Công cụ Kiểm tra lỗi CSV (Dữ liệu) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run kiem-tra-csv`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe kiem-tra-csv
omni-utility run kiem-tra-csv --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `kiem-tra-csv`.
2. Thực thi bằng lệnh `omni-utility run kiem-tra-csv --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Kiểm tra lỗi CSV có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run kiem-tra-csv --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
