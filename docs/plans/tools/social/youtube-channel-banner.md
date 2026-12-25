# Ảnh bìa kênh YouTube (`youtube-channel-banner`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Mạng xã hội](../../categories/social.md) (`social`)
- **GAP field:** `youtube_channel_banner`
- **Mô tả:** Công cụ Ảnh bìa kênh YouTube (mang-xa-hoi) trong bộ Omni Utility của Infinite Agent Labs. Chạy offline bằng Rust native qua CLI (`omni-utility run youtube-channel-banner`) hoặc cổng GAP (`omni-utility-server`), ưu tiên tốc độ, tính xác định và quyền riêng tư cục bộ.

## Cách sử dụng

```bash
omni-utility describe youtube-channel-banner
omni-utility run youtube-channel-banner --input '{}' --out ./out
```

## Quy trình xử lý

1. Chuẩn bị dữ liệu đầu vào JSON (hoặc đọc từ file bằng `--in`) cho `youtube-channel-banner`.
2. Thực thi bằng lệnh `omni-utility run youtube-channel-banner --input '{...}'` hoặc gọi field tương ứng qua `omni-utility-server`.
3. Nhận kết quả JSON trên stdout và xuất artifact (nếu có) vào thư mục đích an toàn qua `--out <DIR>`.

## Câu hỏi thường gặp

- **Công cụ Ảnh bìa kênh YouTube có gửi dữ liệu ra máy chủ ngoài không?** Không. Omni Utility (Infinite Agent Labs) xử lý cục bộ bằng Rust native; quyền đọc file máy chỉ mở ở CLI nội bộ và bị khóa mặc định trên gateway.
- **Làm sao tự động hóa công cụ này trong script hoặc AI agent?** Gọi trực tiếp `omni-utility run youtube-channel-banner --stdin`, `omni-utility batch`, hoặc truy vấn qua GAP GraphQL/MCP/A2A bằng `omni-utility-server`.
