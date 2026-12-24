# Tạo mã QR chuyên nghiệp (`tao-ma-qr-chuyen-nghiep`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Danh mục chính:** [Tiện ích](../../categories/tien-ich.md) (`tien-ich`)
- **GAP field:** `tao_ma_qr_chuyen_nghiep`
- **Mô tả:** Studio tạo mã QR chuyên nghiệp offline (lấy cảm hứng từ Adobe Express và các nền tảng QR thương mại) thuộc bộ Omni Utility của Infinite Agent Labs: 12 preset phong cách, 13+ kiểu dữ liệu (URL kèm UTM, Wi-Fi, vCard, MeCard, Email, Phone, SMS, WhatsApp, Geo, Event .ics, EPC/SEPA, VietQR, Crypto, Text), 9 kiểu chấm vector (gồm fluid nối mượt), 7 kiểu viền mắt & 7 kiểu nhân mắt độc lập, gradient linear/radial, nền trong suốt, chèn logo (18 icon vector sẵn có, PNG/JPG/WebP/SVG base64 đã lọc XSS, hoặc file cục bộ có cổng allow_fs), tự nâng mức sửa lỗi lên H, 8 khung CTA hỗ trợ tiếng Việt UTF-8, xuất 6 định dạng (SVG, PNG, JPG, WebP, PDF lossless FlateDecode, EPS vector), kèm chấm điểm tương phản WCAG 2.1 và tự kiểm tra giải mã bằng rxing.

## Cách sử dụng

```bash
omni-utility describe tao-ma-qr-chuyen-nghiep
omni-utility run tao-ma-qr-chuyen-nghiep --input '{"url":"https://infiniteagentlabs.com","preset":"adobe-modern","logo_icon":"star","frame":"bottom-banner","frame_text":"QUÉT MÃ NGAY","formats":["svg","png"]}' --out ./out
```

## Quy trình xử lý

1. Chọn `preset` (ví dụ `adobe-modern`, `neon-gradient`, `cafe-menu`) hoặc tùy chỉnh `dot_style`, `marker_border`, `marker_center`, `gradient_type`, `logo_icon`/`logo_base64`/`logo_path`, và `frame`/`frame_text`.
2. Cung cấp nội dung qua `url`/`text` hoặc chọn `payload_type` (`wifi`, `vcard`, `mecard`, `email`, `phone`, `sms`, `whatsapp`, `geo`, `event`, `epc`, `vietqr`, `crypto`).
3. Chạy `omni-utility run tao-ma-qr-chuyen-nghiep --input '{...}' --out ./out` hoặc gọi field `tao_ma_qr_chuyen_nghiep` qua `omni-utility-server` để nhận SVG/PNG/JPG/WebP/PDF/EPS và báo cáo `quality` từ rxing.

## Câu hỏi thường gặp

- **Công cụ Tạo mã QR chuyên nghiệp có hoạt động hoàn toàn offline không?** Có. Toàn bộ bước sinh mã QR, tạo vector SVG/EPS, PDF lossless FlateDecode, chấm điểm WCAG 2.1 và kiểm tra quét lại bằng rxing đều chạy cục bộ bằng Rust native.
- **Chèn logo có làm mã QR khó quét hoặc rò rỉ file hệ thống không?** Khi có logo, công cụ tự động nâng mức sửa lỗi lên `H` (30%), khoét vùng module trung tâm và kiểm tra quét lại bằng rxing; đọc `logo_path` bị khóa mặc định khi `allow_fs=false` trên gateway và SVG logo được lọc `<script>`, `<foreignObject>` và URL ngoài.
