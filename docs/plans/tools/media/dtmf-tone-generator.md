# Tạo âm bấm phím DTMF (`dtmf-tone-generator`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Đa phương tiện](../../categories/media.md) (`media`)
- **GAP field:** `dtmf_tone_generator`
- **Mô tả:** Công cụ Tạo âm bấm phím DTMF (da-phuong-tien) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run dtmf-tone-generator`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe dtmf-tone-generator
omni-utility run dtmf-tone-generator --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `dtmf-tone-generator`.
2. Thực thi bằng lệnh `omni-utility run dtmf-tone-generator --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Tạo âm bấm phím DTMF có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run dtmf-tone-generator --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
