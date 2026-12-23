# Báo cáo kiểm thử 521 tool — Omni Utility (Infinite Agent Labs)

Ngày: 2026-12-23 · Binary: `target/debug/omni-utility`

## Tổng quan

| Trạng thái | Số tool | Ý nghĩa |
|---|---:|---|
| PASS | 521 | Chạy thành công với input mẫu |
| NEEDS_INPUT | 0 | Cần input đặc thù/đúng định dạng |
| UNSUPPORTED | 0 | Cần thiết bị/codec/client data |
| FAIL | 0 | Lỗi thực thi |
| TIMEOUT | 0 | Quá 60s |
| **Tổng** | **521** | |

## Tổng hợp thực thi

| Chỉ số | Giá trị |
|---|---:|
| Tổng thời gian đo (1.042 lượt gọi) | 303.4s |
| Artifact tạo ra | 248 |
| Input rỗng: chấp nhận (OK) | 154 |
| Input rỗng: từ chối đúng (INVALID_ARGUMENT...) | 367 |
| Input rỗng: lỗi nội bộ/panic | 0 |

## Theo danh mục

| Danh mục | Tổng | PASS | NEEDS_INPUT | UNSUPPORTED | FAIL |
|---|---:|---:|---:|---:|---:|
| `bao-mat` | 7 | 7 | 0 | 0 | 0 |
| `da-phuong-tien` | 11 | 11 | 0 | 0 | 0 |
| `du-lieu` | 38 | 38 | 0 | 0 | 0 |
| `hinh-anh` | 96 | 96 | 0 | 0 | 0 |
| `kinh-doanh` | 21 | 21 | 0 | 0 | 0 |
| `lap-trinh` | 107 | 107 | 0 | 0 | 0 |
| `mang-xa-hoi` | 16 | 16 | 0 | 0 | 0 |
| `pdf` | 59 | 59 | 0 | 0 | 0 |
| `tep` | 12 | 12 | 0 | 0 | 0 |
| `thiet-ke` | 23 | 23 | 0 | 0 | 0 |
| `tien-ich` | 81 | 81 | 0 | 0 | 0 |
| `van-ban` | 50 | 50 | 0 | 0 | 0 |

## Lỗi thực thi

Không có lỗi thực thi.

## Tool cần input đặc thù


## Tool cần thiết bị/codec/client data


## Phụ lục: từng tool

| # | Slug | Danh mục | Trạng thái | ms | Artifact | Mã | Input rỗng | Ghi chú |
|---:|---|---|---|---:|---:|---|---|---|
| 1 | `anh-bai-dang-instagram` | mang-xa-hoi | PASS | 14955.79 | 1 | OK | OK |  |
| 2 | `anh-bai-dang-linkedin` | mang-xa-hoi | PASS | 9227.55 | 1 | OK | OK |  |
| 3 | `anh-bai-dang-x` | mang-xa-hoi | PASS | 15332.05 | 1 | OK | OK |  |
| 4 | `anh-bia-kenh-youtube` | mang-xa-hoi | PASS | 37280.62 | 1 | OK | OK |  |
| 5 | `anh-bia-linkedin` | mang-xa-hoi | PASS | 11311.89 | 1 | OK | OK |  |
| 6 | `anh-bia-x` | mang-xa-hoi | PASS | 11092.81 | 1 | OK | OK |  |
| 7 | `anh-cham-in-luoi` | hinh-anh | PASS | 134.5 | 1 | OK | INVALID_ARGUMENT |  |
| 8 | `anh-dap-noi` | hinh-anh | PASS | 147.75 | 1 | OK | INVALID_ARGUMENT |  |
| 9 | `anh-den-trang-nguong` | hinh-anh | PASS | 138.45 | 1 | OK | INVALID_ARGUMENT |  |
| 10 | `anh-hai-tong-mau` | hinh-anh | PASS | 138.52 | 1 | OK | INVALID_ARGUMENT |  |
| 11 | `anh-sang-ascii` | hinh-anh | PASS | 189.54 | 0 | OK | INVALID_ARGUMENT |  |
| 12 | `anh-sang-base64` | hinh-anh | PASS | 133.39 | 0 | OK | INVALID_ARGUMENT |  |
| 13 | `anh-sang-ico` | hinh-anh | PASS | 1944.33 | 1 | OK | INVALID_ARGUMENT |  |
| 14 | `anh-sang-pdf` | hinh-anh | PASS | 135.91 | 1 | OK | INVALID_ARGUMENT |  |
| 15 | `anh-sepia` | hinh-anh | PASS | 138.4 | 1 | OK | INVALID_ARGUMENT |  |
| 16 | `anh-solarize` | hinh-anh | PASS | 159.59 | 1 | OK | INVALID_ARGUMENT |  |
| 17 | `anh-song-am` | da-phuong-tien | PASS | 378.62 | 2 | OK | INVALID_ARGUMENT |  |
| 18 | `anh-story-instagram` | mang-xa-hoi | PASS | 30937.89 | 1 | OK | OK |  |
| 19 | `anh-thanh-tranh-chi` | hinh-anh | PASS | 261.46 | 1 | OK | INVALID_ARGUMENT |  |
| 20 | `anh-thu-nho-video` | da-phuong-tien | PASS | 144.71 | 1 | OK | UNSUPPORTED_CODEC |  |
| 21 | `anh-trang-den` | hinh-anh | PASS | 130.02 | 1 | OK | INVALID_ARGUMENT |  |
| 22 | `anh-vo-diem-anh` | hinh-anh | PASS | 134.64 | 1 | OK | INVALID_ARGUMENT |  |
| 23 | `avif-sang-jpg` | hinh-anh | PASS | 140.44 | 1 | OK | INVALID_ARGUMENT |  |
| 24 | `avif-sang-png` | hinh-anh | PASS | 135.32 | 1 | OK | INVALID_ARGUMENT |  |
| 25 | `bang-ma-ascii` | lap-trinh | PASS | 120.23 | 0 | OK | OK |  |
| 26 | `bao-cao-chi-phi` | kinh-doanh | PASS | 350.48 | 2 | OK | OK |  |
| 27 | `base64-ngau-nhien` | bao-mat | PASS | 117.11 | 0 | OK | OK |  |
| 28 | `bien-doi-anh` | hinh-anh | PASS | 127.2 | 1 | OK | INVALID_ARGUMENT |  |
| 29 | `bmp-sang-png` | hinh-anh | PASS | 126.54 | 1 | OK | INVALID_ARGUMENT |  |
| 30 | `bo-cong-cu-pdf` | pdf | PASS | 135.49 | 0 | OK | INVALID_ARGUMENT |  |
| 31 | `bo-goc-anh` | hinh-anh | PASS | 136.57 | 1 | OK | INVALID_ARGUMENT |  |
| 32 | `bo-goc-css` | thiet-ke | PASS | 125.03 | 0 | OK | OK |  |
| 33 | `bo-loc-anh` | hinh-anh | PASS | 144.14 | 1 | OK | INVALID_ARGUMENT |  |
| 34 | `bong-chu-css` | thiet-ke | PASS | 122.41 | 0 | OK | OK |  |
| 35 | `cat-anh` | hinh-anh | PASS | 130.96 | 1 | OK | INVALID_ARGUMENT |  |
| 36 | `cat-anh-hang-loat` | hinh-anh | PASS | 131.35 | 1 | OK | INVALID_ARGUMENT |  |
| 37 | `cat-anh-thanh-luoi` | hinh-anh | PASS | 134.26 | 9 | OK | INVALID_ARGUMENT |  |
| 38 | `cat-anh-tron` | hinh-anh | PASS | 135.12 | 1 | OK | INVALID_ARGUMENT |  |
| 39 | `cat-khoang-trang-dau-cuoi` | van-ban | PASS | 117.05 | 0 | OK | INVALID_ARGUMENT |  |
| 40 | `cat-le-pdf` | pdf | PASS | 124.65 | 1 | OK | INVALID_ARGUMENT |  |
| 41 | `cau-truc-pdf` | pdf | PASS | 124.96 | 0 | OK | INVALID_ARGUMENT |  |
| 42 | `chay-javascript` | lap-trinh | PASS | 148.41 | 1 | OK | INVALID_ARGUMENT |  |
| 43 | `che-thong-tin-anh` | hinh-anh | PASS | 133.56 | 1 | OK | INVALID_ARGUMENT |  |
| 44 | `che-thong-tin-nhay-cam` | van-ban | PASS | 203.97 | 0 | OK | INVALID_ARGUMENT |  |
| 45 | `che-thong-tin-pdf` | pdf | PASS | 142.39 | 1 | OK | INVALID_ARGUMENT |  |
| 46 | `chen-chu-vao-anh` | hinh-anh | PASS | 684.02 | 1 | OK | INVALID_ARGUMENT |  |
| 47 | `chen-watermark-pdf` | pdf | PASS | 1108.79 | 1 | OK | INVALID_ARGUMENT |  |
| 48 | `chi-phi-xang-xe` | tien-ich | PASS | 124.33 | 0 | OK | OK |  |
| 49 | `chia-bai-thanh-thread` | mang-xa-hoi | PASS | 128.41 | 0 | OK | INVALID_ARGUMENT |  |
| 50 | `chia-cidr` | lap-trinh | PASS | 122.89 | 0 | OK | INVALID_ARGUMENT |  |
| 51 | `chia-tien-hoa-don` | tien-ich | PASS | 123.88 | 0 | OK | OK |  |
| 52 | `chinh-gamma-anh` | hinh-anh | PASS | 122.33 | 1 | OK | INVALID_ARGUMENT |  |
| 53 | `chinh-sua-anh` | hinh-anh | PASS | 125.84 | 1 | OK | INVALID_ARGUMENT |  |
| 54 | `chinh-sua-pdf` | pdf | PASS | 1033.78 | 1 | OK | INVALID_ARGUMENT |  |
| 55 | `chon-mau` | thiet-ke | PASS | 117.79 | 0 | OK | OK |  |
| 56 | `chu-bong-bong` | van-ban | PASS | 120.46 | 0 | OK | INVALID_ARGUMENT |  |
| 57 | `chu-gach-ngang` | van-ban | PASS | 119.18 | 0 | OK | INVALID_ARGUMENT |  |
| 58 | `chu-hoa-nho` | van-ban | PASS | 120.25 | 0 | OK | INVALID_ARGUMENT |  |
| 59 | `chu-in-dam` | van-ban | PASS | 120.94 | 0 | OK | INVALID_ARGUMENT |  |
| 60 | `chu-in-nghieng` | van-ban | PASS | 116.06 | 0 | OK | INVALID_ARGUMENT |  |
| 61 | `chu-kieu-dep` | van-ban | PASS | 120.09 | 0 | OK | INVALID_ARGUMENT |  |
| 62 | `chu-kieu-sang-chu-thuong` | van-ban | PASS | 116.26 | 0 | OK | INVALID_ARGUMENT |  |
| 63 | `chu-lon-nguoc` | van-ban | PASS | 134.65 | 0 | OK | INVALID_ARGUMENT |  |
| 64 | `chu-thich-pdf` | pdf | PASS | 154.41 | 1 | OK | INVALID_ARGUMENT |  |
| 65 | `chu-viet-tay` | van-ban | PASS | 125.97 | 0 | OK | INVALID_ARGUMENT |  |
| 66 | `chuoi-ngau-nhien` | lap-trinh | PASS | 129.08 | 0 | OK | OK |  |
| 67 | `chup-anh-ma-nguon` | lap-trinh | PASS | 709.16 | 1 | OK | OK |  |
| 68 | `chup-anh-webcam` | hinh-anh | PASS | 124.48 | 1 | OK | UNSUPPORTED_FORMAT |  |
| 69 | `chup-trang-pdf` | pdf | PASS | 491.22 | 1 | OK | INVALID_ARGUMENT |  |
| 70 | `chuyen-chu-hoa` | lap-trinh | PASS | 125.92 | 0 | OK | INVALID_ARGUMENT |  |
| 71 | `chuyen-chu-thuong` | lap-trinh | PASS | 134.66 | 0 | OK | INVALID_ARGUMENT |  |
| 72 | `chuyen-code-point` | lap-trinh | PASS | 123.05 | 0 | OK | INVALID_ARGUMENT |  |
| 73 | `chuyen-dinh-dang-anh` | hinh-anh | PASS | 352.56 | 1 | OK | INVALID_ARGUMENT |  |
| 74 | `chuyen-doi-curl` | lap-trinh | PASS | 125.39 | 0 | OK | INVALID_ARGUMENT |  |
| 75 | `chuyen-doi-dia-chi-ip` | lap-trinh | PASS | 122.49 | 0 | OK | INVALID_ARGUMENT |  |
| 76 | `chuyen-doi-svg` | thiet-ke | PASS | 362.13 | 1 | OK | INVALID_ARGUMENT |  |
| 77 | `chuyen-doi-timestamp` | lap-trinh | PASS | 112.41 | 0 | OK | INVALID_ARGUMENT |  |
| 78 | `chuyen-ma-ascii` | lap-trinh | PASS | 119.14 | 0 | OK | INVALID_ARGUMENT |  |
| 79 | `chuyen-van-ban-bat-phan` | lap-trinh | PASS | 133.36 | 0 | OK | INVALID_ARGUMENT |  |
| 80 | `chuyen-van-ban-nhi-phan` | lap-trinh | PASS | 130.55 | 0 | OK | INVALID_ARGUMENT |  |
| 81 | `chuyen-yaml-json` | du-lieu | PASS | 130.98 | 0 | OK | INVALID_ARGUMENT |  |
| 82 | `co-chu-co-gian` | thiet-ke | PASS | 136.25 | 0 | OK | OK |  |
| 83 | `cong-tru-ngay` | tien-ich | PASS | 133.85 | 0 | OK | INVALID_ARGUMENT |  |
| 84 | `cong-tru-thoi-gian` | tien-ich | PASS | 122.28 | 0 | OK | OK |  |
| 85 | `csv-sang-json` | du-lieu | PASS | 122.47 | 0 | OK | INVALID_ARGUMENT |  |
| 86 | `csv-sang-sql` | du-lieu | PASS | 120.41 | 0 | OK | INVALID_ARGUMENT |  |
| 87 | `csv-sang-tsv` | du-lieu | PASS | 116.47 | 0 | OK | INVALID_ARGUMENT |  |
| 88 | `dai-ip-sang-cidr` | lap-trinh | PASS | 130.98 | 0 | OK | INVALID_ARGUMENT |  |
| 89 | `danh-so-bates-pdf` | pdf | PASS | 938.25 | 1 | OK | INVALID_ARGUMENT |  |
| 90 | `danh-so-dong` | van-ban | PASS | 135.03 | 0 | OK | INVALID_ARGUMENT |  |
| 91 | `danh-so-trang-pdf` | pdf | PASS | 853.57 | 1 | OK | INVALID_ARGUMENT |  |
| 92 | `dao-mau-anh` | hinh-anh | PASS | 135.56 | 1 | OK | INVALID_ARGUMENT |  |
| 93 | `dao-nguoc-dong` | van-ban | PASS | 123.5 | 0 | OK | INVALID_ARGUMENT |  |
| 94 | `dao-nguoc-trang-pdf` | pdf | PASS | 134.78 | 1 | OK | INVALID_ARGUMENT |  |
| 95 | `dat-mat-khau-pdf` | pdf | PASS | 753.07 | 1 | OK | INVALID_ARGUMENT |  |
| 96 | `dat-ten-nhanh-git` | lap-trinh | PASS | 130.8 | 0 | OK | OK |  |
| 97 | `dau-trang-chan-trang-pdf` | pdf | PASS | 860.82 | 1 | OK | INVALID_ARGUMENT |  |
| 98 | `dem-doan-van` | van-ban | PASS | 113.46 | 0 | OK | INVALID_ARGUMENT |  |
| 99 | `dem-ky-tu` | van-ban | PASS | 119.4 | 0 | OK | INVALID_ARGUMENT |  |
| 100 | `dem-ky-tu-mang-xa-hoi` | mang-xa-hoi | PASS | 150.48 | 0 | OK | INVALID_ARGUMENT |  |
| 101 | `dem-ngay-lam-viec` | tien-ich | PASS | 125.6 | 0 | OK | INVALID_ARGUMENT |  |
| 102 | `dem-nguoc-su-kien` | tien-ich | PASS | 122.93 | 0 | OK | OK |  |
| 103 | `dem-so-cau` | van-ban | PASS | 122.36 | 0 | OK | INVALID_ARGUMENT |  |
| 104 | `dem-so-dong` | van-ban | PASS | 119.74 | 0 | OK | INVALID_ARGUMENT |  |
| 105 | `dem-trang-pdf` | pdf | PASS | 143.38 | 0 | OK | INVALID_ARGUMENT |  |
| 106 | `dem-tu` | van-ban | PASS | 136.29 | 0 | OK | INVALID_ARGUMENT |  |
| 107 | `dem-tu-pdf` | pdf | PASS | 137.61 | 0 | OK | INVALID_ARGUMENT |  |
| 108 | `diem-hoa-von` | kinh-doanh | PASS | 116.75 | 0 | OK | INVALID_ARGUMENT |  |
| 109 | `dinh-dang-caption` | mang-xa-hoi | PASS | 153.06 | 0 | OK | INVALID_ARGUMENT |  |
| 110 | `dinh-dang-csv` | du-lieu | PASS | 156.3 | 0 | OK | INVALID_ARGUMENT |  |
| 111 | `dinh-dang-iso-8601` | tien-ich | PASS | 154.51 | 0 | OK | OK |  |
| 112 | `dinh-dang-json` | du-lieu | PASS | 130.93 | 0 | OK | INVALID_ARGUMENT |  |
| 113 | `dinh-dang-markdown` | van-ban | PASS | 135.62 | 0 | OK | INVALID_ARGUMENT |  |
| 114 | `dinh-dang-sql` | lap-trinh | PASS | 122.25 | 0 | OK | INVALID_ARGUMENT |  |
| 115 | `dinh-dang-xml` | lap-trinh | PASS | 120.95 | 0 | OK | INVALID_ARGUMENT |  |
| 116 | `dinh-dang-yaml` | lap-trinh | PASS | 116.38 | 0 | OK | INVALID_ARGUMENT |  |
| 117 | `doc-pdf` | pdf | PASS | 150.26 | 0 | OK | INVALID_ARGUMENT |  |
| 118 | `doc-query-string` | lap-trinh | PASS | 119.1 | 0 | OK | INVALID_ARGUMENT |  |
| 119 | `doc-so-thanh-chu` | tien-ich | PASS | 119.09 | 0 | OK | OK |  |
| 120 | `doc-so-tien-bang-chu` | tien-ich | PASS | 128.94 | 0 | OK | OK |  |
| 121 | `doi-co-anh-mang-xa-hoi` | mang-xa-hoi | PASS | 342.69 | 1 | OK | INVALID_ARGUMENT |  |
| 122 | `doi-dau-phan-cach-csv` | du-lieu | PASS | 133.99 | 0 | OK | INVALID_ARGUMENT |  |
| 123 | `doi-don-vi` | tien-ich | PASS | 164.7 | 0 | OK | OK |  |
| 124 | `doi-don-vi-chieu-dai` | tien-ich | PASS | 140.74 | 0 | OK | OK |  |
| 125 | `doi-don-vi-dien-tich` | tien-ich | PASS | 119.32 | 0 | OK | OK |  |
| 126 | `doi-don-vi-du-lieu` | tien-ich | PASS | 149.39 | 0 | OK | OK |  |
| 127 | `doi-don-vi-khoi-luong` | tien-ich | PASS | 140.06 | 0 | OK | OK |  |
| 128 | `doi-don-vi-nhiet-do` | tien-ich | PASS | 136.47 | 0 | OK | OK |  |
| 129 | `doi-don-vi-the-tich` | tien-ich | PASS | 123.9 | 0 | OK | OK |  |
| 130 | `doi-don-vi-toc-do` | tien-ich | PASS | 130.71 | 0 | OK | OK |  |
| 131 | `doi-he-co-so` | lap-trinh | PASS | 167.61 | 0 | OK | OK |  |
| 132 | `doi-kho-giay-pdf` | pdf | PASS | 171.25 | 1 | OK | INVALID_ARGUMENT |  |
| 133 | `doi-kich-thuoc-anh` | hinh-anh | PASS | 171.71 | 1 | OK | INVALID_ARGUMENT |  |
| 134 | `doi-kich-thuoc-hang-loat` | hinh-anh | PASS | 179.95 | 1 | OK | INVALID_ARGUMENT |  |
| 135 | `doi-kieu-chu` | van-ban | PASS | 147.06 | 0 | OK | INVALID_ARGUMENT |  |
| 136 | `doi-mat-khau-pdf` | pdf | PASS | 717.93 | 1 | OK | INVALID_ARGUMENT |  |
| 137 | `doi-mui-gio` | tien-ich | PASS | 149.61 | 0 | OK | INVALID_ARGUMENT |  |
| 138 | `doi-px-sang-rem` | lap-trinh | PASS | 141.51 | 0 | OK | OK |  |
| 139 | `doi-px-sang-vw` | lap-trinh | PASS | 123.1 | 0 | OK | OK |  |
| 140 | `doi-so-la-ma` | tien-ich | PASS | 116.03 | 0 | OK | INVALID_ARGUMENT |  |
| 141 | `doi-ten-tep-hang-loat` | tep | PASS | 196.92 | 1 | OK | OK |  |
| 142 | `doi-tong-mau-anh` | hinh-anh | PASS | 169.74 | 1 | OK | INVALID_ARGUMENT |  |
| 143 | `dong-dau-anh` | hinh-anh | PASS | 417.97 | 1 | OK | INVALID_ARGUMENT |  |
| 144 | `dong-dau-ngay-pdf` | pdf | PASS | 851.27 | 1 | OK | INVALID_ARGUMENT |  |
| 145 | `dong-ho-bam-gio` | tien-ich | PASS | 128.79 | 0 | OK | OK |  |
| 146 | `dong-ho-pomodoro` | tien-ich | PASS | 132.46 | 0 | OK | OK |  |
| 147 | `dong-ho-the-gioi` | tien-ich | PASS | 127.72 | 0 | OK | OK |  |
| 148 | `du-phong-doanh-thu` | kinh-doanh | PASS | 137.18 | 0 | OK | OK |  |
| 149 | `escape-chuoi-json` | du-lieu | PASS | 124.26 | 0 | OK | INVALID_ARGUMENT |  |
| 150 | `favicon-tu-chu` | hinh-anh | PASS | 4908.13 | 10 | OK | OK |  |
| 151 | `ghep-anh-man-hinh-doc` | hinh-anh | PASS | 100.43 | 1 | OK | INVALID_ARGUMENT |  |
| 152 | `ghep-anh-man-hinh-ngang` | hinh-anh | PASS | 110.19 | 1 | OK | INVALID_ARGUMENT |  |
| 153 | `ghep-nhieu-anh` | hinh-anh | PASS | 120.87 | 1 | OK | INVALID_ARGUMENT |  |
| 154 | `ghep-nhieu-trang-1-to-pdf` | pdf | PASS | 138.71 | 1 | OK | INVALID_ARGUMENT |  |
| 155 | `ghi-am-giong-noi` | da-phuong-tien | PASS | 90.61 | 1 | OK | UNSUPPORTED_FORMAT |  |
| 156 | `giai-ma-base64` | lap-trinh | PASS | 95.18 | 0 | OK | INVALID_ARGUMENT |  |
| 157 | `giai-ma-jwt` | lap-trinh | PASS | 82.67 | 0 | OK | INVALID_ARGUMENT |  |
| 158 | `giai-ma-tep` | tep | PASS | 10007.85 | 1 | OK | INVALID_ARGUMENT |  |
| 159 | `giai-ma-thuc-the-html` | lap-trinh | PASS | 122.03 | 0 | OK | INVALID_ARGUMENT |  |
| 160 | `giai-ma-url` | lap-trinh | PASS | 110.35 | 0 | OK | INVALID_ARGUMENT |  |
| 161 | `giai-ma-van-ban` | van-ban | PASS | 27434.07 | 0 | OK | INVALID_ARGUMENT |  |
| 162 | `giai-nen-zip` | tep | PASS | 119.65 | 0 | OK | INVALID_ARGUMENT |  |
| 163 | `giai-phuong-trinh-bac-hai` | tien-ich | PASS | 135.37 | 0 | OK | OK |  |
| 164 | `giai-thich-cron` | lap-trinh | PASS | 121.25 | 0 | OK | INVALID_ARGUMENT |  |
| 165 | `giam-mau-anh` | hinh-anh | PASS | 125.31 | 1 | OK | INVALID_ARGUMENT |  |
| 166 | `gieo-xuc-xac` | tien-ich | PASS | 124.6 | 0 | OK | OK |  |
| 167 | `gif-sang-png` | hinh-anh | PASS | 124.01 | 1 | OK | INVALID_ARGUMENT |  |
| 168 | `gioi-han-quyen-pdf` | pdf | PASS | 647.14 | 1 | OK | INVALID_ARGUMENT |  |
| 169 | `giu-xuong-dong-instagram` | mang-xa-hoi | PASS | 120.75 | 0 | OK | INVALID_ARGUMENT |  |
| 170 | `go-mat-khau-pdf` | pdf | PASS | 449.44 | 1 | OK | INVALID_ARGUMENT |  |
| 171 | `gop-cot-csv` | du-lieu | PASS | 118.79 | 0 | OK | INVALID_ARGUMENT |  |
| 172 | `gop-pdf` | pdf | PASS | 122.14 | 1 | OK | INVALID_ARGUMENT |  |
| 173 | `gui-yeu-cau-http` | lap-trinh | PASS | 116.62 | 0 | NETWORK_DENIED | INVALID_ARGUMENT | expected SSRF block (NETWORK_DENIED): cleartext http:// scheme denied for `127.0.0.1` |
| 174 | `hen-gio-dem-nguoc` | tien-ich | PASS | 105.05 | 0 | OK | OK |  |
| 175 | `hex-ngau-nhien` | bao-mat | PASS | 104.51 | 0 | OK | OK |  |
| 176 | `hex-sang-van-ban` | lap-trinh | PASS | 107.22 | 0 | OK | INVALID_ARGUMENT |  |
| 177 | `hien-thi-khoang-trang` | lap-trinh | PASS | 102.83 | 0 | OK | INVALID_ARGUMENT |  |
| 178 | `hieu-ung-anh` | hinh-anh | PASS | 109.69 | 1 | OK | INVALID_ARGUMENT |  |
| 179 | `hieu-ung-kinh-mo` | thiet-ke | PASS | 101.68 | 0 | OK | OK |  |
| 180 | `hieu-ung-toi-goc` | hinh-anh | PASS | 118.68 | 1 | OK | INVALID_ARGUMENT |  |
| 181 | `hoa-don-chieu-le` | kinh-doanh | PASS | 302.44 | 2 | OK | OK |  |
| 182 | `hoa-don-theo-gio` | kinh-doanh | PASS | 273.27 | 2 | OK | OK |  |
| 183 | `html-sang-markdown` | van-ban | PASS | 146.6 | 0 | OK | INVALID_ARGUMENT |  |
| 184 | `html-sang-pdf` | pdf | PASS | 766.54 | 1 | OK | OK |  |
| 185 | `hut-mau-tu-anh` | hinh-anh | PASS | 149.97 | 0 | OK | INVALID_ARGUMENT |  |
| 186 | `in-booklet-pdf` | pdf | PASS | 95.62 | 1 | OK | INVALID_ARGUMENT |  |
| 187 | `jpg-sang-png` | hinh-anh | PASS | 87.11 | 1 | OK | INVALID_ARGUMENT |  |
| 188 | `jpg-sang-webp` | hinh-anh | PASS | 98.39 | 1 | OK | INVALID_ARGUMENT |  |
| 189 | `json-sang-csv` | du-lieu | PASS | 104.22 | 0 | OK | INVALID_ARGUMENT |  |
| 190 | `json-sang-sql` | du-lieu | PASS | 76.91 | 0 | OK | INVALID_ARGUMENT |  |
| 191 | `json-sang-typescript` | du-lieu | PASS | 88.5 | 0 | OK | INVALID_ARGUMENT |  |
| 192 | `khoang-cach-giua-hai-ngay` | tien-ich | PASS | 90.9 | 0 | OK | INVALID_ARGUMENT |  |
| 193 | `khoi-phuc-json-long-nhau` | du-lieu | PASS | 89.62 | 0 | OK | INVALID_ARGUMENT |  |
| 194 | `khung-cua-so-macos` | hinh-anh | PASS | 358.06 | 1 | OK | INVALID_ARGUMENT |  |
| 195 | `khung-cua-so-windows` | hinh-anh | PASS | 331.09 | 1 | OK | INVALID_ARGUMENT |  |
| 196 | `khung-vien-anh` | hinh-anh | PASS | 101.86 | 1 | OK | INVALID_ARGUMENT |  |
| 197 | `kich-thuoc-trang-pdf` | pdf | PASS | 92.64 | 0 | OK | INVALID_ARGUMENT |  |
| 198 | `kiem-tra-an-toan-jwt` | bao-mat | PASS | 87.84 | 0 | OK | INVALID_ARGUMENT |  |
| 199 | `kiem-tra-ban-phim` | lap-trinh | PASS | 86.06 | 0 | OK | UNSUPPORTED_FORMAT |  |
| 200 | `kiem-tra-csv` | du-lieu | PASS | 89.59 | 0 | OK | INVALID_ARGUMENT |  |
| 201 | `kiem-tra-font` | thiet-ke | PASS | 165.88 | 0 | OK | INVALID_ARGUMENT |  |
| 202 | `kiem-tra-json` | du-lieu | PASS | 78.33 | 0 | OK | INVALID_ARGUMENT |  |
| 203 | `kiem-tra-mau-pdf` | pdf | PASS | 86.86 | 0 | OK | INVALID_ARGUMENT |  |
| 204 | `kiem-tra-regex` | lap-trinh | PASS | 89.05 | 0 | OK | INVALID_ARGUMENT |  |
| 205 | `kiem-tra-so-nguyen-to` | tien-ich | PASS | 86.39 | 0 | OK | OK |  |
| 206 | `kiem-tra-tep` | tep | PASS | 87.32 | 0 | OK | INVALID_ARGUMENT |  |
| 207 | `kiem-tra-tuong-phan` | thiet-ke | PASS | 92.44 | 0 | OK | OK |  |
| 208 | `kiem-tra-xml` | lap-trinh | PASS | 85.28 | 0 | OK | INVALID_ARGUMENT |  |
| 209 | `kieu-camel-case` | lap-trinh | PASS | 89.62 | 0 | OK | INVALID_ARGUMENT |  |
| 210 | `kieu-constant-case` | lap-trinh | PASS | 81.51 | 0 | OK | INVALID_ARGUMENT |  |
| 211 | `kieu-dot-case` | lap-trinh | PASS | 88.52 | 0 | OK | INVALID_ARGUMENT |  |
| 212 | `kieu-kebab-case` | lap-trinh | PASS | 85.21 | 0 | OK | INVALID_ARGUMENT |  |
| 213 | `kieu-pascal-case` | lap-trinh | PASS | 82.8 | 0 | OK | INVALID_ARGUMENT |  |
| 214 | `kieu-path-case` | lap-trinh | PASS | 81.48 | 0 | OK | INVALID_ARGUMENT |  |
| 215 | `kieu-snake-case` | lap-trinh | PASS | 83.76 | 0 | OK | INVALID_ARGUMENT |  |
| 216 | `ky-ten-pdf` | pdf | PASS | 530.54 | 1 | OK | INVALID_ARGUMENT |  |
| 217 | `lam-dep-css` | lap-trinh | PASS | 85.69 | 0 | OK | INVALID_ARGUMENT |  |
| 218 | `lam-dep-html` | lap-trinh | PASS | 90.05 | 0 | OK | INVALID_ARGUMENT |  |
| 219 | `lam-mo-anh` | hinh-anh | PASS | 138.7 | 1 | OK | INVALID_ARGUMENT |  |
| 220 | `lam-net-anh` | hinh-anh | PASS | 151.97 | 1 | OK | INVALID_ARGUMENT |  |
| 221 | `lam-phang-json` | du-lieu | PASS | 111.37 | 0 | OK | INVALID_ARGUMENT |  |
| 222 | `lam-phang-pdf` | pdf | PASS | 90.97 | 1 | OK | INVALID_ARGUMENT |  |
| 223 | `lam-sach-csv` | du-lieu | PASS | 88.98 | 0 | OK | INVALID_ARGUMENT |  |
| 224 | `lam-sach-duong-link` | lap-trinh | PASS | 81.55 | 0 | OK | INVALID_ARGUMENT |  |
| 225 | `lam-sach-van-ban` | van-ban | PASS | 77.07 | 0 | OK | INVALID_ARGUMENT |  |
| 226 | `lat-anh` | hinh-anh | PASS | 93.28 | 1 | OK | INVALID_ARGUMENT |  |
| 227 | `lay-bang-mau-tu-anh` | hinh-anh | PASS | 154.19 | 1 | OK | INVALID_ARGUMENT |  |
| 228 | `lenh-git-thuong-dung` | lap-trinh | PASS | 86.5 | 0 | OK | OK |  |
| 229 | `loc-email-tu-van-ban` | van-ban | PASS | 93.07 | 0 | OK | INVALID_ARGUMENT |  |
| 230 | `loc-hashtag` | van-ban | PASS | 95.0 | 0 | OK | INVALID_ARGUMENT |  |
| 231 | `loc-link-markdown` | van-ban | PASS | 85.47 | 0 | OK | INVALID_ARGUMENT |  |
| 232 | `loc-link-tu-van-ban` | van-ban | PASS | 85.13 | 0 | OK | INVALID_ARGUMENT |  |
| 233 | `loc-mention` | van-ban | PASS | 92.95 | 0 | OK | INVALID_ARGUMENT |  |
| 234 | `loc-so-dien-thoai` | van-ban | PASS | 94.34 | 0 | OK | INVALID_ARGUMENT |  |
| 235 | `loc-so-tu-van-ban` | van-ban | PASS | 88.47 | 0 | OK | INVALID_ARGUMENT |  |
| 236 | `ma-hoa-base32` | lap-trinh | PASS | 81.5 | 0 | OK | INVALID_ARGUMENT |  |
| 237 | `ma-hoa-base64` | lap-trinh | PASS | 86.22 | 0 | OK | INVALID_ARGUMENT |  |
| 238 | `ma-hoa-rot13` | lap-trinh | PASS | 85.53 | 0 | OK | INVALID_ARGUMENT |  |
| 239 | `ma-hoa-tep` | tep | PASS | 7247.58 | 1 | OK | INVALID_ARGUMENT |  |
| 240 | `ma-hoa-thuc-the-html` | lap-trinh | PASS | 73.78 | 0 | OK | INVALID_ARGUMENT |  |
| 241 | `ma-hoa-url` | lap-trinh | PASS | 72.09 | 0 | OK | INVALID_ARGUMENT |  |
| 242 | `ma-hoa-van-ban` | van-ban | PASS | 12114.46 | 0 | OK | INVALID_ARGUMENT |  |
| 243 | `ma-morse` | lap-trinh | PASS | 67.65 | 0 | OK | INVALID_ARGUMENT |  |
| 244 | `ma-qr` | tien-ich | PASS | 220.89 | 2 | OK | OK |  |
| 245 | `markdown-sang-html` | van-ban | PASS | 118.86 | 0 | OK | INVALID_ARGUMENT |  |
| 246 | `markdown-sang-pdf` | pdf | PASS | 426.15 | 1 | OK | OK |  |
| 247 | `may-danh-nhip` | tien-ich | PASS | 105.76 | 1 | OK | OK |  |
| 248 | `may-tinh-khoa-hoc` | tien-ich | PASS | 74.55 | 0 | OK | INVALID_ARGUMENT |  |
| 249 | `mo-phong-mu-mau` | hinh-anh | PASS | 75.84 | 1 | OK | INVALID_ARGUMENT |  |
| 250 | `mo-phong-mu-mau-anh` | hinh-anh | PASS | 77.07 | 1 | OK | INVALID_ARGUMENT |  |
| 251 | `mockup-dien-thoai` | hinh-anh | PASS | 286.47 | 1 | OK | INVALID_ARGUMENT |  |
| 252 | `mockup-laptop` | hinh-anh | PASS | 260.85 | 1 | OK | INVALID_ARGUMENT |  |
| 253 | `mockup-trinh-duyet` | hinh-anh | PASS | 255.55 | 1 | OK | INVALID_ARGUMENT |  |
| 254 | `muc-tieu-tiet-kiem` | tien-ich | PASS | 65.73 | 0 | OK | INVALID_ARGUMENT |  |
| 255 | `nen-anh` | hinh-anh | PASS | 75.04 | 1 | OK | INVALID_ARGUMENT |  |
| 256 | `nen-nhieu-hat` | thiet-ke | PASS | 67.33 | 1 | OK | OK |  |
| 257 | `nen-pdf` | pdf | PASS | 69.73 | 1 | OK | INVALID_ARGUMENT |  |
| 258 | `ngoac-kep-cong` | van-ban | PASS | 63.72 | 0 | OK | INVALID_ARGUMENT |  |
| 259 | `nhan-ban-trang-pdf` | pdf | PASS | 69.06 | 1 | OK | INVALID_ARGUMENT |  |
| 260 | `nhan-dien-loai-tep` | tep | PASS | 73.76 | 0 | OK | INVALID_ARGUMENT |  |
| 261 | `pdf-sang-html` | pdf | PASS | 74.47 | 1 | OK | INVALID_ARGUMENT |  |
| 262 | `pdf-sang-jpg` | pdf | PASS | 364.39 | 1 | OK | INVALID_ARGUMENT |  |
| 263 | `pdf-sang-png` | pdf | PASS | 230.27 | 1 | OK | INVALID_ARGUMENT |  |
| 264 | `pdf-sang-van-ban` | pdf | PASS | 74.95 | 0 | OK | INVALID_ARGUMENT |  |
| 265 | `pdf-sang-webp` | pdf | PASS | 343.15 | 1 | OK | INVALID_ARGUMENT |  |
| 266 | `pdf-thanh-anh` | hinh-anh | PASS | 223.45 | 1 | OK | INVALID_ARGUMENT |  |
| 267 | `phan-tich-csv` | du-lieu | PASS | 66.27 | 0 | OK | INVALID_ARGUMENT |  |
| 268 | `phan-tich-dung-luong` | tep | PASS | 64.47 | 0 | OK | OK |  |
| 269 | `phan-tich-dung-luong-pdf` | pdf | PASS | 69.19 | 0 | OK | INVALID_ARGUMENT |  |
| 270 | `phan-tich-link-github` | lap-trinh | PASS | 66.57 | 0 | OK | INVALID_ARGUMENT |  |
| 271 | `phan-tich-semver` | lap-trinh | PASS | 64.8 | 0 | OK | INVALID_ARGUMENT |  |
| 272 | `phan-tich-svg` | thiet-ke | PASS | 179.17 | 0 | OK | INVALID_ARGUMENT |  |
| 273 | `phan-tich-url` | lap-trinh | PASS | 65.05 | 0 | OK | INVALID_ARGUMENT |  |
| 274 | `phan-tich-user-agent` | lap-trinh | PASS | 63.57 | 0 | OK | OK |  |
| 275 | `phan-tich-van-ban` | van-ban | PASS | 67.15 | 0 | OK | INVALID_ARGUMENT |  |
| 276 | `phan-tram-thay-doi` | tien-ich | PASS | 70.2 | 0 | OK | INVALID_ARGUMENT |  |
| 277 | `phep-chia-lay-du` | tien-ich | PASS | 67.94 | 0 | OK | OK |  |
| 278 | `phien-ban-pdf` | pdf | PASS | 70.69 | 0 | OK | INVALID_ARGUMENT |  |
| 279 | `pho-tan-so-am-thanh` | da-phuong-tien | PASS | 135.03 | 2 | OK | INVALID_ARGUMENT |  |
| 280 | `phoi-font-chu` | thiet-ke | PASS | 123.3 | 0 | OK | OK |  |
| 281 | `phong-cach-neo-brutalism` | thiet-ke | PASS | 68.02 | 0 | OK | OK |  |
| 282 | `phong-chu-pdf` | pdf | PASS | 66.75 | 0 | OK | INVALID_ARGUMENT |  |
| 283 | `phu-mau-anh` | hinh-anh | PASS | 70.42 | 1 | OK | INVALID_ARGUMENT |  |
| 284 | `png-sang-jpg` | hinh-anh | PASS | 70.64 | 1 | OK | INVALID_ARGUMENT |  |
| 285 | `png-sang-webp` | hinh-anh | PASS | 73.51 | 1 | OK | INVALID_ARGUMENT |  |
| 286 | `powerpoint-sang-pdf` | pdf | PASS | 412.31 | 1 | OK | INVALID_ARGUMENT |  |
| 287 | `qr-danh-thiep` | tien-ich | PASS | 306.15 | 3 | OK | OK |  |
| 288 | `qr-wifi` | tien-ich | PASS | 200.11 | 2 | OK | OK |  |
| 289 | `quan-ly-trang-pdf` | pdf | PASS | 68.37 | 1 | OK | INVALID_ARGUMENT |  |
| 290 | `quay-man-hinh` | da-phuong-tien | PASS | 82.66 | 1 | OK | UNSUPPORTED_FORMAT |  |
| 291 | `quay-video-webcam` | da-phuong-tien | PASS | 83.24 | 1 | OK | UNSUPPORTED_FORMAT |  |
| 292 | `quet-ma-qr` | tien-ich | PASS | 76.41 | 0 | OK | INVALID_ARGUMENT |  |
| 293 | `quet-tan-so` | da-phuong-tien | PASS | 74.18 | 1 | OK | OK |  |
| 294 | `quy-tac-72` | tien-ich | PASS | 66.24 | 0 | OK | INVALID_ARGUMENT |  |
| 295 | `quy-tac-tam-suat` | tien-ich | PASS | 66.0 | 0 | OK | INVALID_ARGUMENT |  |
| 296 | `san-choi-css` | lap-trinh | PASS | 70.77 | 1 | OK | INVALID_ARGUMENT |  |
| 297 | `san-choi-html-css-js` | lap-trinh | PASS | 74.44 | 1 | OK | INVALID_ARGUMENT |  |
| 298 | `sap-xep-dong` | van-ban | PASS | 63.71 | 0 | OK | INVALID_ARGUMENT |  |
| 299 | `sap-xep-khoa-json` | du-lieu | PASS | 65.02 | 0 | OK | INVALID_ARGUMENT |  |
| 300 | `sap-xep-trang-pdf` | pdf | PASS | 69.44 | 1 | OK | INVALID_ARGUMENT |  |
| 301 | `so-sanh-don-gia` | tien-ich | PASS | 62.72 | 0 | OK | INVALID_ARGUMENT |  |
| 302 | `so-sanh-hai-anh` | hinh-anh | PASS | 76.07 | 1 | OK | INVALID_ARGUMENT |  |
| 303 | `so-sanh-hai-tep` | tep | PASS | 65.26 | 0 | OK | INVALID_ARGUMENT |  |
| 304 | `so-sanh-json` | du-lieu | PASS | 63.94 | 0 | OK | INVALID_ARGUMENT |  |
| 305 | `so-sanh-markdown` | van-ban | PASS | 68.56 | 0 | OK | OK |  |
| 306 | `so-sanh-pdf` | pdf | PASS | 81.52 | 0 | OK | INVALID_ARGUMENT |  |
| 307 | `so-sanh-semver` | lap-trinh | PASS | 66.07 | 0 | OK | INVALID_ARGUMENT |  |
| 308 | `so-sanh-van-ban` | van-ban | PASS | 66.11 | 0 | OK | OK |  |
| 309 | `so-sanh-van-ban-diff` | lap-trinh | PASS | 63.86 | 0 | OK | OK |  |
| 310 | `soan-thao-markdown` | van-ban | PASS | 104.65 | 0 | OK | INVALID_ARGUMENT |  |
| 311 | `soi-doi-tuong-pdf` | pdf | PASS | 69.29 | 0 | OK | INVALID_ARGUMENT |  |
| 312 | `soi-ky-tu-unicode` | lap-trinh | PASS | 67.28 | 0 | OK | INVALID_ARGUMENT |  |
| 313 | `song-binaural` | da-phuong-tien | PASS | 78.56 | 1 | OK | OK |  |
| 314 | `studio-anh-chup-man-hinh` | hinh-anh | PASS | 222.99 | 1 | OK | INVALID_ARGUMENT |  |
| 315 | `studio-json` | du-lieu | PASS | 64.59 | 0 | OK | INVALID_ARGUMENT |  |
| 316 | `svg-sang-png` | hinh-anh | PASS | 179.23 | 1 | OK | INVALID_ARGUMENT |  |
| 317 | `tach-chu-ky` | hinh-anh | PASS | 70.17 | 1 | OK | INVALID_ARGUMENT |  |
| 318 | `tach-chuoi-bang-regex` | lap-trinh | PASS | 68.29 | 0 | OK | INVALID_ARGUMENT |  |
| 319 | `tach-cot-csv` | du-lieu | PASS | 67.87 | 0 | OK | INVALID_ARGUMENT |  |
| 320 | `tach-duong-vien-anh` | hinh-anh | PASS | 77.68 | 1 | OK | INVALID_ARGUMENT |  |
| 321 | `tach-khung-gif` | hinh-anh | PASS | 66.17 | 1 | OK | INVALID_ARGUMENT |  |
| 322 | `tach-khung-hinh-video` | da-phuong-tien | PASS | 64.77 | 2 | OK | UNSUPPORTED_CODEC |  |
| 323 | `tach-pdf` | pdf | PASS | 69.53 | 1 | OK | INVALID_ARGUMENT |  |
| 324 | `tach-trang-chan-le-pdf` | pdf | PASS | 68.3 | 1 | OK | INVALID_ARGUMENT |  |
| 325 | `tao-am-dtmf` | da-phuong-tien | PASS | 79.22 | 1 | OK | OK |  |
| 326 | `tao-am-tan-so` | tien-ich | PASS | 74.63 | 1 | OK | OK |  |
| 327 | `tao-anh-dai-dien` | mang-xa-hoi | PASS | 190.72 | 1 | OK | OK |  |
| 328 | `tao-anh-gia-lap` | hinh-anh | PASS | 191.85 | 2 | OK | OK |  |
| 329 | `tao-anh-mang-xa-hoi` | mang-xa-hoi | PASS | 4310.79 | 1 | OK | OK |  |
| 330 | `tao-anh-meme` | hinh-anh | PASS | 249.06 | 1 | OK | INVALID_ARGUMENT |  |
| 331 | `tao-anh-og` | lap-trinh | PASS | 2854.13 | 1 | OK | OK |  |
| 332 | `tao-bang-mau` | thiet-ke | PASS | 218.98 | 2 | OK | OK |  |
| 333 | `tao-bao-gia` | kinh-doanh | PASS | 183.36 | 2 | OK | OK |  |
| 334 | `tao-bien-lai` | kinh-doanh | PASS | 182.81 | 2 | OK | OK |  |
| 335 | `tao-blob-svg` | thiet-ke | PASS | 65.42 | 1 | OK | OK |  |
| 336 | `tao-bong-do-css` | thiet-ke | PASS | 64.35 | 0 | OK | OK |  |
| 337 | `tao-cap-khoa` | lap-trinh | PASS | 65.56 | 0 | OK | OK |  |
| 338 | `tao-clamp-css` | lap-trinh | PASS | 64.06 | 0 | OK | OK |  |
| 339 | `tao-commit-message` | lap-trinh | PASS | 65.63 | 0 | OK | OK |  |
| 340 | `tao-contact-sheet` | hinh-anh | PASS | 375.39 | 1 | OK | INVALID_ARGUMENT |  |
| 341 | `tao-csv-gia-lap` | du-lieu | PASS | 68.85 | 0 | OK | OK |  |
| 342 | `tao-cum-mat-khau` | bao-mat | PASS | 65.64 | 0 | OK | OK |  |
| 343 | `tao-don-dat-hang` | kinh-doanh | PASS | 186.19 | 2 | OK | OK |  |
| 344 | `tao-du-lieu-gia-lap` | du-lieu | PASS | 63.92 | 0 | OK | OK |  |
| 345 | `tao-favicon` | hinh-anh | PASS | 2095.6 | 10 | OK | INVALID_ARGUMENT |  |
| 346 | `tao-file-gitignore` | lap-trinh | PASS | 67.53 | 0 | OK | OK |  |
| 347 | `tao-giay-ghi-co` | kinh-doanh | PASS | 211.99 | 2 | OK | OK |  |
| 348 | `tao-gif-tu-anh` | hinh-anh | PASS | 126.35 | 1 | OK | INVALID_ARGUMENT |  |
| 349 | `tao-gradient-css` | thiet-ke | PASS | 72.91 | 0 | OK | OK |  |
| 350 | `tao-hashtag` | mang-xa-hoi | PASS | 77.83 | 0 | OK | INVALID_ARGUMENT |  |
| 351 | `tao-hinh-nen-gradient` | hinh-anh | PASS | 78.03 | 1 | OK | OK |  |
| 352 | `tao-hoa-don-ban-hang` | kinh-doanh | PASS | 173.66 | 2 | OK | OK |  |
| 353 | `tao-hoa-tiet-svg` | hinh-anh | PASS | 189.8 | 2 | OK | OK |  |
| 354 | `tao-icon-ung-dung` | hinh-anh | PASS | 6101.93 | 6 | OK | INVALID_ARGUMENT |  |
| 355 | `tao-json-gia-lap` | lap-trinh | PASS | 69.91 | 0 | OK | OK |  |
| 356 | `tao-jwt` | lap-trinh | PASS | 68.74 | 0 | OK | INVALID_ARGUMENT |  |
| 357 | `tao-khoa-bi-mat` | lap-trinh | PASS | 71.64 | 0 | OK | OK |  |
| 358 | `tao-khoa-rsa` | lap-trinh | PASS | 10387.5 | 0 | OK | OK |  |
| 359 | `tao-khoa-ssh` | lap-trinh | PASS | 122.64 | 0 | OK | OK |  |
| 360 | `tao-kiem-tra-json-schema` | du-lieu | PASS | 119.3 | 0 | OK | INVALID_ARGUMENT |  |
| 361 | `tao-lenh-curl` | lap-trinh | PASS | 140.36 | 0 | OK | INVALID_ARGUMENT |  |
| 362 | `tao-lenh-httpie` | lap-trinh | PASS | 126.18 | 0 | OK | INVALID_ARGUMENT |  |
| 363 | `tao-lenh-sql-insert` | lap-trinh | PASS | 129.8 | 0 | OK | OK |  |
| 364 | `tao-link-utm` | lap-trinh | PASS | 119.23 | 0 | OK | INVALID_ARGUMENT |  |
| 365 | `tao-ma-axios` | lap-trinh | PASS | 116.73 | 0 | OK | INVALID_ARGUMENT |  |
| 366 | `tao-ma-bam-hash` | lap-trinh | PASS | 119.74 | 0 | OK | OK |  |
| 367 | `tao-ma-ean` | tien-ich | PASS | 162.18 | 2 | OK | INVALID_ARGUMENT |  |
| 368 | `tao-ma-fetch` | lap-trinh | PASS | 117.46 | 0 | OK | INVALID_ARGUMENT |  |
| 369 | `tao-ma-pin` | bao-mat | PASS | 124.44 | 0 | OK | OK |  |
| 370 | `tao-ma-totp` | lap-trinh | PASS | 126.78 | 0 | OK | INVALID_ARGUMENT |  |
| 371 | `tao-ma-upc` | tien-ich | PASS | 144.7 | 2 | OK | INVALID_ARGUMENT |  |
| 372 | `tao-ma-vach` | tien-ich | PASS | 160.11 | 2 | OK | INVALID_ARGUMENT |  |
| 373 | `tao-mat-khau` | tien-ich | PASS | 140.67 | 0 | OK | OK |  |
| 374 | `tao-mau-ngau-nhien` | tien-ich | PASS | 160.05 | 0 | OK | OK |  |
| 375 | `tao-menh-de-sql-in` | lap-trinh | PASS | 157.99 | 0 | OK | OK |  |
| 376 | `tao-mesh-gradient` | hinh-anh | PASS | 152.71 | 1 | OK | OK |  |
| 377 | `tao-muc-luc-markdown` | van-ban | PASS | 161.26 | 0 | OK | INVALID_ARGUMENT |  |
| 378 | `tao-nanoid` | lap-trinh | PASS | 141.78 | 0 | OK | OK |  |
| 379 | `tao-nen-css` | hinh-anh | PASS | 128.58 | 0 | OK | OK |  |
| 380 | `tao-neumorphism` | thiet-ke | PASS | 152.61 | 0 | OK | OK |  |
| 381 | `tao-nut-css` | thiet-ke | PASS | 124.88 | 0 | OK | OK |  |
| 382 | `tao-phieu-dong-goi` | kinh-doanh | PASS | 336.69 | 2 | OK | OK |  |
| 383 | `tao-phieu-tinh-tien` | kinh-doanh | PASS | 382.58 | 2 | OK | OK |  |
| 384 | `tao-query-string` | lap-trinh | PASS | 120.57 | 0 | OK | OK |  |
| 385 | `tao-slug-url` | lap-trinh | PASS | 120.91 | 0 | OK | INVALID_ARGUMENT |  |
| 386 | `tao-so-ngau-nhien` | tien-ich | PASS | 120.79 | 0 | OK | OK |  |
| 387 | `tao-sprite-sheet` | hinh-anh | PASS | 139.11 | 3 | OK | INVALID_ARGUMENT |  |
| 388 | `tao-ten-ngau-nhien` | tien-ich | PASS | 117.73 | 0 | OK | OK |  |
| 389 | `tao-tep-zip` | tep | PASS | 123.27 | 1 | OK | OK |  |
| 390 | `tao-texture-nhieu` | hinh-anh | PASS | 158.77 | 1 | OK | OK |  |
| 391 | `tao-tieng-on` | tien-ich | PASS | 153.51 | 1 | OK | OK |  |
| 392 | `tao-uuid` | lap-trinh | PASS | 127.26 | 0 | OK | OK |  |
| 393 | `tao-van-ban-mau` | van-ban | PASS | 138.81 | 0 | OK | OK |  |
| 394 | `tep-dinh-kem-pdf` | pdf | PASS | 150.6 | 0 | OK | INVALID_ARGUMENT |  |
| 395 | `thang-co-chu` | thiet-ke | PASS | 137.39 | 0 | OK | OK |  |
| 396 | `thang-khoang-cach` | thiet-ke | PASS | 121.27 | 0 | OK | OK |  |
| 397 | `them-chu-thich-anh` | hinh-anh | PASS | 289.04 | 1 | OK | INVALID_ARGUMENT |  |
| 398 | `them-hat-phim` | hinh-anh | PASS | 135.8 | 1 | OK | INVALID_ARGUMENT |  |
| 399 | `them-le-pdf` | pdf | PASS | 146.86 | 1 | OK | INVALID_ARGUMENT |  |
| 400 | `thoat-ky-tu-regex` | lap-trinh | PASS | 124.66 | 0 | OK | INVALID_ARGUMENT |  |
| 401 | `thoat-ky-tu-unicode` | lap-trinh | PASS | 123.06 | 0 | OK | INVALID_ARGUMENT |  |
| 402 | `thoi-gian-doc` | van-ban | PASS | 122.61 | 0 | OK | INVALID_ARGUMENT |  |
| 403 | `thoi-gian-tuong-doi` | tien-ich | PASS | 127.43 | 0 | OK | OK |  |
| 404 | `thong-tin-trinh-duyet` | lap-trinh | PASS | 122.05 | 0 | OK | UNSUPPORTED_FORMAT |  |
| 405 | `thu-gon-css` | lap-trinh | PASS | 126.18 | 0 | OK | INVALID_ARGUMENT |  |
| 406 | `thu-gon-html` | lap-trinh | PASS | 129.24 | 0 | OK | INVALID_ARGUMENT |  |
| 407 | `thu-gon-json` | du-lieu | PASS | 121.58 | 0 | OK | INVALID_ARGUMENT |  |
| 408 | `thu-gon-sql` | lap-trinh | PASS | 120.42 | 0 | OK | INVALID_ARGUMENT |  |
| 409 | `thu-vien-regex` | lap-trinh | PASS | 122.56 | 0 | OK | OK |  |
| 410 | `thumbnail-youtube` | mang-xa-hoi | PASS | 9676.18 | 1 | OK | OK |  |
| 411 | `tim-cum-tu-lap` | van-ban | PASS | 148.68 | 0 | OK | INVALID_ARGUMENT |  |
| 412 | `tim-tep-trung-lap` | tep | PASS | 127.05 | 0 | OK | OK |  |
| 413 | `tim-tu-trung-lap` | van-ban | PASS | 132.3 | 0 | OK | INVALID_ARGUMENT |  |
| 414 | `tim-va-thay-the` | van-ban | PASS | 122.16 | 0 | OK | INVALID_ARGUMENT |  |
| 415 | `tinh-bien-loi-nhuan` | kinh-doanh | PASS | 126.07 | 0 | OK | INVALID_ARGUMENT |  |
| 416 | `tinh-cagr` | tien-ich | PASS | 125.95 | 0 | OK | INVALID_ARGUMENT |  |
| 417 | `tinh-calo-hang-ngay` | tien-ich | PASS | 142.34 | 0 | OK | OK |  |
| 418 | `tinh-chi-so-bmi` | tien-ich | PASS | 135.74 | 0 | OK | INVALID_ARGUMENT |  |
| 419 | `tinh-cpc` | kinh-doanh | PASS | 121.19 | 0 | OK | INVALID_ARGUMENT |  |
| 420 | `tinh-cpm` | kinh-doanh | PASS | 119.8 | 0 | OK | INVALID_ARGUMENT |  |
| 421 | `tinh-ctr` | kinh-doanh | PASS | 129.25 | 0 | OK | INVALID_ARGUMENT |  |
| 422 | `tinh-dau-tu-dinh-ky` | tien-ich | PASS | 135.15 | 0 | OK | OK |  |
| 423 | `tinh-do-lech-chuan` | du-lieu | PASS | 125.26 | 0 | OK | INVALID_ARGUMENT |  |
| 424 | `tinh-do-phan-giai` | tien-ich | PASS | 136.67 | 0 | OK | OK |  |
| 425 | `tinh-dpi-in-an` | thiet-ke | PASS | 127.16 | 0 | OK | OK |  |
| 426 | `tinh-gia-freelance` | tien-ich | PASS | 121.56 | 0 | OK | OK |  |
| 427 | `tinh-giai-thua` | tien-ich | PASS | 125.49 | 0 | OK | OK |  |
| 428 | `tinh-giam-gia` | tien-ich | PASS | 123.99 | 0 | OK | OK |  |
| 429 | `tinh-hoa-hong` | kinh-doanh | PASS | 138.66 | 0 | OK | OK |  |
| 430 | `tinh-ipv6` | lap-trinh | PASS | 139.05 | 0 | OK | INVALID_ARGUMENT |  |
| 431 | `tinh-lai-don` | tien-ich | PASS | 128.69 | 0 | OK | OK |  |
| 432 | `tinh-lai-kep` | tien-ich | PASS | 120.85 | 0 | OK | OK |  |
| 433 | `tinh-lai-vay` | tien-ich | PASS | 139.47 | 0 | OK | INVALID_ARGUMENT |  |
| 434 | `tinh-lam-phat` | tien-ich | PASS | 137.33 | 0 | OK | OK |  |
| 435 | `tinh-logarit` | tien-ich | PASS | 159.95 | 0 | OK | INVALID_ARGUMENT |  |
| 436 | `tinh-luoi-cot` | lap-trinh | PASS | 161.82 | 0 | OK | OK |  |
| 437 | `tinh-luong-gross-net` | tien-ich | PASS | 132.57 | 0 | OK | OK |  |
| 438 | `tinh-luy-thua` | tien-ich | PASS | 129.68 | 0 | OK | OK |  |
| 439 | `tinh-ma-bam-tep` | lap-trinh | PASS | 158.5 | 0 | OK | INVALID_ARGUMENT |  |
| 440 | `tinh-markup` | kinh-doanh | PASS | 144.8 | 0 | OK | INVALID_ARGUMENT |  |
| 441 | `tinh-pace-chay-bo` | tien-ich | PASS | 111.37 | 0 | OK | INVALID_ARGUMENT |  |
| 442 | `tinh-phan-so` | tien-ich | PASS | 112.85 | 0 | OK | OK |  |
| 443 | `tinh-phan-tram` | tien-ich | PASS | 123.97 | 0 | OK | INVALID_ARGUMENT |  |
| 444 | `tinh-phan-vi` | du-lieu | PASS | 105.59 | 0 | OK | INVALID_ARGUMENT |  |
| 445 | `tinh-quyen-chmod` | lap-trinh | PASS | 108.29 | 0 | OK | OK |  |
| 446 | `tinh-roas` | kinh-doanh | PASS | 113.94 | 0 | OK | INVALID_ARGUMENT |  |
| 447 | `tinh-roi` | tien-ich | PASS | 111.54 | 0 | OK | INVALID_ARGUMENT |  |
| 448 | `tinh-subnet` | lap-trinh | PASS | 111.13 | 0 | OK | INVALID_ARGUMENT |  |
| 449 | `tinh-thoi-luong` | tien-ich | PASS | 119.85 | 0 | OK | OK |  |
| 450 | `tinh-thong-ke-mo-ta` | du-lieu | PASS | 114.55 | 0 | OK | INVALID_ARGUMENT |  |
| 451 | `tinh-thue-vat` | tien-ich | PASS | 113.29 | 0 | OK | OK |  |
| 452 | `tinh-tien-dien` | tien-ich | PASS | 113.29 | 0 | OK | OK |  |
| 453 | `tinh-tien-tip` | tien-ich | PASS | 103.26 | 0 | OK | OK |  |
| 454 | `tinh-tra-gop-emi` | tien-ich | PASS | 112.12 | 0 | OK | INVALID_ARGUMENT |  |
| 455 | `tinh-trung-binh-cong` | tien-ich | PASS | 108.13 | 0 | OK | INVALID_ARGUMENT |  |
| 456 | `tinh-tuoi` | tien-ich | PASS | 116.26 | 0 | OK | INVALID_ARGUMENT |  |
| 457 | `tinh-ty-le` | tien-ich | PASS | 112.7 | 0 | OK | INVALID_ARGUMENT |  |
| 458 | `tinh-ty-le-khung-hinh` | thiet-ke | PASS | 107.6 | 0 | OK | OK |  |
| 459 | `tinh-vay-mua-nha` | tien-ich | PASS | 120.71 | 0 | OK | INVALID_ARGUMENT |  |
| 460 | `toi-uu-anh-web` | hinh-anh | PASS | 125.51 | 1 | OK | INVALID_ARGUMENT |  |
| 461 | `toi-uu-svg` | thiet-ke | PASS | 104.51 | 0 | OK | INVALID_ARGUMENT |  |
| 462 | `tra-cuu-mime` | lap-trinh | PASS | 105.35 | 0 | OK | OK |  |
| 463 | `tra-header-http` | lap-trinh | PASS | 111.97 | 0 | OK | OK |  |
| 464 | `tra-ma-trang-thai-http` | lap-trinh | PASS | 108.0 | 0 | OK | OK |  |
| 465 | `trich-anh-tu-pdf` | pdf | PASS | 96.54 | 0 | OK | INVALID_ARGUMENT |  |
| 466 | `trich-trang-pdf` | pdf | PASS | 112.78 | 1 | OK | INVALID_ARGUMENT |  |
| 467 | `trich-xuat-bang-regex` | lap-trinh | PASS | 113.2 | 0 | OK | INVALID_ARGUMENT |  |
| 468 | `trinh-chieu-pdf` | pdf | PASS | 145.14 | 0 | OK | INVALID_ARGUMENT |  |
| 469 | `trinh-sua-csv` | du-lieu | PASS | 122.41 | 0 | OK | INVALID_ARGUMENT |  |
| 470 | `trinh-xem-anh` | hinh-anh | PASS | 144.74 | 1 | OK | INVALID_ARGUMENT |  |
| 471 | `trung-binh-co-trong-so` | tien-ich | PASS | 118.59 | 0 | OK | INVALID_ARGUMENT |  |
| 472 | `truy-van-jsonpath` | du-lieu | PASS | 106.3 | 0 | OK | INVALID_ARGUMENT |  |
| 473 | `tsv-sang-csv` | du-lieu | PASS | 103.73 | 0 | OK | INVALID_ARGUMENT |  |
| 474 | `tuan-thu-may` | tien-ich | PASS | 98.09 | 0 | OK | INVALID_ARGUMENT |  |
| 475 | `ty-le-chuyen-doi` | kinh-doanh | PASS | 104.06 | 0 | OK | INVALID_ARGUMENT |  |
| 476 | `ty-le-vang` | lap-trinh | PASS | 103.34 | 0 | OK | OK |  |
| 477 | `ucln-bcnn` | tien-ich | PASS | 109.9 | 0 | OK | OK |  |
| 478 | `unescape-chuoi-json` | du-lieu | PASS | 100.75 | 0 | OK | OK |  |
| 479 | `unix-timestamp-hien-tai` | lap-trinh | PASS | 108.44 | 0 | OK | OK |  |
| 480 | `van-ban-sang-hex` | lap-trinh | PASS | 102.29 | 0 | OK | INVALID_ARGUMENT |  |
| 481 | `van-ban-sang-pdf` | pdf | PASS | 567.14 | 1 | OK | OK |  |
| 482 | `ve-bieu-do-tu-csv` | du-lieu | PASS | 303.38 | 2 | OK | INVALID_ARGUMENT |  |
| 483 | `ve-pixel-art` | hinh-anh | PASS | 94.76 | 2 | OK | OK |  |
| 484 | `viet-hoa-chu-cai-dau` | lap-trinh | PASS | 100.4 | 0 | OK | INVALID_ARGUMENT |  |
| 485 | `viet-hoa-dau-cau` | lap-trinh | PASS | 100.33 | 0 | OK | INVALID_ARGUMENT |  |
| 486 | `vietqr` | kinh-doanh | PASS | 338.36 | 2 | OK | INVALID_ARGUMENT |  |
| 487 | `vong-quay-ngau-nhien` | tien-ich | PASS | 89.96 | 0 | OK | INVALID_ARGUMENT |  |
| 488 | `webp-sang-jpg` | hinh-anh | PASS | 106.49 | 1 | OK | INVALID_ARGUMENT |  |
| 489 | `webp-sang-png` | hinh-anh | PASS | 105.45 | 1 | OK | INVALID_ARGUMENT |  |
| 490 | `word-sang-pdf` | pdf | PASS | 533.54 | 1 | OK | INVALID_ARGUMENT |  |
| 491 | `xao-tron-dong` | van-ban | PASS | 81.69 | 0 | OK | INVALID_ARGUMENT |  |
| 492 | `xem-cau-truc-thu-muc` | tep | PASS | 92.64 | 0 | OK | OK |  |
| 493 | `xem-csv` | du-lieu | PASS | 88.84 | 0 | OK | INVALID_ARGUMENT |  |
| 494 | `xem-exif-anh` | bao-mat | PASS | 87.5 | 0 | OK | INVALID_ARGUMENT |  |
| 495 | `xem-json-dang-cay` | du-lieu | PASS | 85.94 | 0 | OK | INVALID_ARGUMENT |  |
| 496 | `xem-kich-thuoc-anh` | hinh-anh | PASS | 91.13 | 0 | OK | INVALID_ARGUMENT |  |
| 497 | `xem-ma-hex` | lap-trinh | PASS | 91.41 | 0 | OK | INVALID_ARGUMENT |  |
| 498 | `xem-metadata-anh` | hinh-anh | PASS | 89.83 | 0 | OK | INVALID_ARGUMENT |  |
| 499 | `xem-noi-dung-zip` | tep | PASS | 93.57 | 0 | OK | INVALID_ARGUMENT |  |
| 500 | `xem-thong-tin-am-thanh` | da-phuong-tien | PASS | 139.23 | 0 | OK | INVALID_ARGUMENT |  |
| 501 | `xem-truoc-markdown` | van-ban | PASS | 167.45 | 0 | OK | INVALID_ARGUMENT |  |
| 502 | `xen-ke-trang-pdf` | pdf | PASS | 121.1 | 1 | OK | INVALID_ARGUMENT |  |
| 503 | `xoa-dong-trong` | van-ban | PASS | 95.37 | 0 | OK | INVALID_ARGUMENT |  |
| 504 | `xoa-dong-trung-csv` | du-lieu | PASS | 92.26 | 0 | OK | INVALID_ARGUMENT |  |
| 505 | `xoa-dong-trung-lap` | van-ban | PASS | 90.55 | 0 | OK | INVALID_ARGUMENT |  |
| 506 | `xoa-exif-anh` | bao-mat | PASS | 87.55 | 1 | OK | INVALID_ARGUMENT |  |
| 507 | `xoa-khoang-trang-thua` | van-ban | PASS | 81.62 | 0 | OK | INVALID_ARGUMENT |  |
| 508 | `xoa-metadata-anh` | hinh-anh | PASS | 88.96 | 1 | OK | INVALID_ARGUMENT |  |
| 509 | `xoa-metadata-pdf` | pdf | PASS | 87.31 | 1 | OK | INVALID_ARGUMENT |  |
| 510 | `xoa-nen-anh` | hinh-anh | PASS | 89.77 | 1 | OK | INVALID_ARGUMENT |  |
| 511 | `xoa-nen-trang` | hinh-anh | PASS | 152.2 | 1 | OK | INVALID_ARGUMENT |  |
| 512 | `xoa-phong-xanh` | hinh-anh | PASS | 125.67 | 1 | OK | INVALID_ARGUMENT |  |
| 513 | `xoa-tham-so-utm` | lap-trinh | PASS | 110.78 | 0 | OK | INVALID_ARGUMENT |  |
| 514 | `xoa-the-html` | van-ban | PASS | 122.42 | 0 | OK | INVALID_ARGUMENT |  |
| 515 | `xoa-trang-pdf` | pdf | PASS | 130.63 | 1 | OK | INVALID_ARGUMENT |  |
| 516 | `xoa-trang-trong-pdf` | pdf | PASS | 244.99 | 1 | OK | INVALID_ARGUMENT |  |
| 517 | `xoay-anh` | hinh-anh | PASS | 128.31 | 1 | OK | INVALID_ARGUMENT |  |
| 518 | `xoay-anh-hang-loat` | hinh-anh | PASS | 128.4 | 1 | OK | INVALID_ARGUMENT |  |
| 519 | `xoay-trang-pdf` | pdf | PASS | 141.41 | 1 | OK | INVALID_ARGUMENT |  |
| 520 | `xu-ly-anh-hang-loat` | hinh-anh | PASS | 144.17 | 1 | OK | INVALID_ARGUMENT |  |
| 521 | `xu-ly-o-trong-csv` | du-lieu | PASS | 131.09 | 0 | OK | INVALID_ARGUMENT |  |
