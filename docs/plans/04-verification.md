# Kiểm thử & xác minh

## 1. Nguyên tắc

- Không có “chạy được” chung chung: mỗi slug có hợp đồng input/output và test.
- Test phải bắt được lỗi người dùng thấy: input rỗng, Unicode tiếng Việt, file hỏng, giới hạn, định dạng lạ.
- So sánh kết quả bằng **fixture và assert xác định**, không so bằng mắt.
- Test nhanh (mili-giây) chạy mỗi lần đổi; test artifact nặng chạy theo nhóm.

## 2. Tầng test

| Tầng | Nội dung | Lệnh |
|---|---|---|
| Registry | 521 slug, category, schema, không trùng | `cargo test -p omni-utility-core registry` |
| Contract | mỗi slug ≥ 3 case | `cargo test -p omni-utility-tools contracts` |
| Property | round-trip codec, CSV, JSON, base64, hash | `cargo test -p omni-utility-tools properties` |
| Artifact | magic bytes, MIME, kích thước, sha256 | `cargo test -p omni-utility-tools artifacts` |
| GAP | describe/query/mutate/foreach/error | `cargo test -p omni-utility-gap` |
| Agent | router, search, loop, provider mock | `cargo test -p omni-utility-agent` |
| E2E | server + HTTP + MCP | `cargo test -p omni-utility-server` |

## 3. Bộ dữ liệu kiểm thử (fixtures)

Mỗi tool có thể có `tests/fixtures/<slug>/`:

```text
case-01.input.json
case-01.expected.json        # hoặc .txt/.bin
case-02...
meta.json                    # mô tả case, ngày tạo, ghi chú dung sai
```

- Case tối thiểu: happy path, input rỗng/không hợp lệ, biên (max/min/Unicode).
- Hiện trạng: `coverage.rs` (521 route) + `robustness.rs` (521 không panic) + `contracts.rs` (7 nhóm).
- Với tool file: thêm fixture nhỏ (< 100 KB) và expected hash.
- Với tool ngẫu nhiên: input có `seed`, expected deterministic.
- Với tool thời gian: input có `now`/`timezone`, không dùng đồng hồ hệ thống.

## 4. So sánh

### Text/JSON

- So sánh byte-for-byte sau khi chuẩn hoá newline theo policy của tool.
- Unicode: giữ nguyên NFC/NFD như input; test riêng tiếng Việt có dấu, emoji, combining marks.
- JSON: so sánh canonical (sắp xếp key) nếu tool không cam kết thứ tự; tool `dinh-dang-json` cam kết thứ tự → byte.

### Ảnh

- Decode cả hai, so sánh kích thước, channels, alpha.
- Pixel: MAE ≤ 1/255 cho filter; hash bằng `image_hasher` nếu thuật toán cho phép sai khác.
- Nén: so sánh SSIM ≥ 0.995 và dung lượng trong ±5% (hoặc ghi rõ).
- Metadata: EXIF orientation phải chuẩn hoá trước khi so.

### PDF

- Trang: số trang, kích thước, rotation, text extract.
- Render: render 150 DPI, so sánh perceptual hash; tolerance ghi trong `meta.json`.
- Bảo mật: `qpdf --check` (nếu có) + thử mở bằng `lopdf`.
- Không so byte vì timestamp/ID.

### Audio/Video

- WAV: sample rate, channels, bit depth, duration; so waveform MAE.
- GIF: số frame, delay, kích thước, palette; hash từng frame.
- Video: container/codec/duration/frame count; render 3 frame đại diện. Nếu codec không hỗ trợ native → test lỗi `UNSUPPORTED_CODEC` thay vì fake output.

## 5. Quy trình xác minh chuẩn

1. Xác định hợp đồng input/output, giới hạn byte và mã lỗi `ErrorCode`.
2. Cài đặt handler Rust (`#![forbid(unsafe_code)]`) kèm contract test trong `crates/omni-utility-tools`.
3. Chạy `omni-utility run <slug> --input case-01.input.json` (và kiểm thử biên/lỗi).
4. Pass đầy đủ cổng kiểm tra: `cargo fmt` (scoped), `clippy -D warnings`, `cargo test --workspace`, `scripts/run_all_tools.py`, `scripts/check_plans.py`.
5. Chỉ đánh dấu tool hoàn tất khi test và tài liệu plan đều cập nhật.

## 6. Kiểm tra tích hợp

```bash
cargo fmt -p omni-utility-core -p omni-utility-tools -p omni-utility-agent -p omni-utility-gap -p omni-utility-cli -p omni-utility-server -- --check
cargo clippy --workspace --all-targets -- -D warnings -A deprecated
cargo test --workspace
cargo test -p omni-utility-gap
omni-utility list --json | jq 'length == 521'
python3 scripts/check_plans.py   # mọi slug có plan + link hợp lệ
```

## 7. Báo cáo coverage

Sinh `docs/coverage.md`:

| Category | Tổng | Handler | ≥3 test | Gate |
|---|---:|---:|---:|---:|
| ... | ... | ... | ... | ... |

Không dùng số liệu ước lượng; đếm từ registry và test thực tế.

## 8. Sai khác được phép

Ghi vào `meta.json` của tool, tối đa 3 dòng:

- font rendering khác do font bundle;
- metadata timestamp;
- codec implementation khác (kèm tolerance).

Không được phép: bỏ qua validation, trả output rỗng, dùng placeholder, hay trả kết quả xấp xỉ khi hợp đồng yêu cầu chính xác.
