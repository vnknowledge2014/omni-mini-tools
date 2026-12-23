# Kiểm tra số nguyên tố (`kiem-tra-so-nguyen-to`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Tiện ích](../../categories/tien-ich.md) (`tien-ich`)
- **GAP field:** `kiem_tra_so_nguyen_to`
- **Mô tả:** Công cụ Kiểm tra số nguyên tố (Tiện ích) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run kiem-tra-so-nguyen-to`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe kiem-tra-so-nguyen-to
omni-utility run kiem-tra-so-nguyen-to --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `kiem-tra-so-nguyen-to`.
2. Thực thi bằng lệnh `omni-utility run kiem-tra-so-nguyen-to --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Kiểm tra số nguyên tố có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run kiem-tra-so-nguyen-to --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
