# Pro QR Generator (`pro-qr-generator`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Utilities](../../categories/utilities.md) (`utilities`)
- **GAP field:** `pro_qr_generator`
- **Description:** Offline professional QR code studio (inspired by Adobe Express and commercial QR platforms) in Omni Utility by Infinite Agent Labs: 12 style presets, 13+ payload types (URL with UTM, Wi-Fi, vCard, MeCard, Email, Phone, SMS, WhatsApp, Geo, Event .ics, EPC/SEPA, VietQR, Crypto, Text), 9 vector dot styles (including connected fluid dots), 7 independent marker border & 7 marker center styles, linear/radial gradients, transparent backgrounds, center logos (18 built-in vector icons, XSS-sanitized PNG/JPG/WebP/SVG base64, or local files gated by allow_fs), automatic error-correction upgrade to H, 8 UTF-8 CTA frames, 6 export formats (SVG, PNG, JPG, WebP, lossless FlateDecode PDF, vector EPS), WCAG 2.1 contrast scoring, and automated rxing scan verification.

## Usage

```bash
omni-utility describe pro-qr-generator
omni-utility run pro-qr-generator --input '{"url":"https://infiniteagentlabs.com","preset":"adobe-modern","logo_icon":"star","frame":"bottom-banner","frame_text":"SCAN ME","formats":["svg","png"]}' --out ./out
```

## Workflow

1. Choose a `preset` (for example `adobe-modern`, `neon-gradient`, `cafe-menu`) or customize `dot_style`, `marker_border`, `marker_center`, `gradient_type`, `logo_icon`/`logo_base64`/`logo_path`, and `frame`/`frame_text`.
2. Provide content via `url`/`text` or pick a `payload_type` (`wifi`, `vcard`, `mecard`, `email`, `phone`, `sms`, `whatsapp`, `geo`, `event`, `epc`, `vietqr`, `crypto`).
3. Run `omni-utility run pro-qr-generator --input '{...}' --out ./out` or call the `pro_qr_generator` field via `omni-utility-server` to get SVG/PNG/JPG/WebP/PDF/EPS outputs and the rxing `quality` report.

## FAQ

- **Does Pro QR Generator run completely offline?** Yes. QR generation, SVG/EPS vector rendering, lossless FlateDecode PDF export, WCAG 2.1 contrast scoring, and rxing scan verification all run locally in native Rust.
- **Can adding a logo hurt scannability or expose local files?** When a logo is present, error correction automatically upgrades to `H` (30%), the center module cutout is cleared, and rxing verifies scannability. Reading `logo_path` is blocked by default when `allow_fs=false` on the gateway, and SVG logos are stripped of `<script>`, `<foreignObject>`, and external URLs.
