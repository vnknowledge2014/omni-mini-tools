# 522-Tool Selftest Report — Omni Utility (Infinite Agent Labs)

Date: 2026-12-26 · Binary: `target/release/omni-utility`

## Summary

| Status | Tools | Meaning |
|---|---:|---|
| PASS | 522 | Succeeded with sample input |
| NEEDS_INPUT | 0 | Requires specific/formatted input |
| UNSUPPORTED | 0 | Requires device/codec/client data |
| FAIL | 0 | Execution error |
| TIMEOUT | 0 | Exceeded 90s |
| **Total** | **522** | |

## Execution Totals

| Metric | Value |
|---|---:|
| Total measured runtime (1,044 invocations) | 44.1s |
| Artifacts generated | 254 |
| Empty input: accepted (OK) | 154 |
| Empty input: properly rejected (INVALID_ARGUMENT...) | 368 |
| Empty input: internal error/panic | 0 |

## By Category

| Category | Total | PASS | NEEDS_INPUT | UNSUPPORTED | FAIL |
|---|---:|---:|---:|---:|---:|
| `business` | 21 | 21 | 0 | 0 | 0 |
| `data` | 38 | 38 | 0 | 0 | 0 |
| `design` | 23 | 23 | 0 | 0 | 0 |
| `developer` | 107 | 107 | 0 | 0 | 0 |
| `file` | 12 | 12 | 0 | 0 | 0 |
| `image` | 96 | 96 | 0 | 0 | 0 |
| `media` | 11 | 11 | 0 | 0 | 0 |
| `pdf` | 59 | 59 | 0 | 0 | 0 |
| `security` | 7 | 7 | 0 | 0 | 0 |
| `social` | 16 | 16 | 0 | 0 | 0 |
| `text` | 50 | 50 | 0 | 0 | 0 |
| `utilities` | 82 | 82 | 0 | 0 | 0 |

## Execution Failures

No execution failures.

## Tools Needing Specific Input


## Tools Requiring Device/Codec/Client Data


## Appendix: Per-Tool Results

| # | Slug | Category | Status | ms | Artifacts | Code | Empty Input | Notes |
|---:|---|---|---|---:|---:|---|---|---|
| 1 | `add-image-border` | image | PASS | 51.94 | 1 | OK | INVALID_ARGUMENT |  |
| 2 | `add-pdf-margins` | pdf | PASS | 50.48 | 1 | OK | INVALID_ARGUMENT |  |
| 3 | `add-text-to-image` | image | PASS | 118.22 | 1 | OK | INVALID_ARGUMENT |  |
| 4 | `age-calculator` | utilities | PASS | 42.65 | 0 | OK | INVALID_ARGUMENT |  |
| 5 | `amount-to-words` | utilities | PASS | 51.11 | 0 | OK | OK |  |
| 6 | `analyze-csv` | data | PASS | 53.11 | 0 | OK | INVALID_ARGUMENT |  |
| 7 | `analyze-storage-size` | file | PASS | 41.87 | 0 | OK | OK |  |
| 8 | `analyze-svg` | design | PASS | 84.79 | 0 | OK | INVALID_ARGUMENT |  |
| 9 | `annotate-image` | image | PASS | 46.84 | 1 | OK | INVALID_ARGUMENT |  |
| 10 | `annotate-pdf` | pdf | PASS | 47.56 | 1 | OK | INVALID_ARGUMENT |  |
| 11 | `app-icon-generator` | image | PASS | 353.93 | 6 | OK | INVALID_ARGUMENT |  |
| 12 | `area-converter` | utilities | PASS | 44.9 | 0 | OK | OK |  |
| 13 | `ascii-converter` | developer | PASS | 46.16 | 0 | OK | INVALID_ARGUMENT |  |
| 14 | `ascii-table` | developer | PASS | 47.43 | 0 | OK | OK |  |
| 15 | `aspect-ratio-calculator` | design | PASS | 41.65 | 0 | OK | OK |  |
| 16 | `audio-info` | media | PASS | 39.29 | 0 | OK | INVALID_ARGUMENT |  |
| 17 | `audio-spectrogram` | media | PASS | 43.59 | 2 | OK | INVALID_ARGUMENT |  |
| 18 | `audio-waveform-image` | media | PASS | 100.58 | 2 | OK | INVALID_ARGUMENT |  |
| 19 | `avatar-generator` | social | PASS | 95.52 | 1 | OK | OK |  |
| 20 | `average-calculator` | utilities | PASS | 41.99 | 0 | OK | INVALID_ARGUMENT |  |
| 21 | `avif-to-jpg` | image | PASS | 347.03 | 1 | OK | INVALID_ARGUMENT |  |
| 22 | `avif-to-png` | image | PASS | 327.85 | 1 | OK | INVALID_ARGUMENT |  |
| 23 | `axios-code-generator` | developer | PASS | 48.78 | 0 | OK | INVALID_ARGUMENT |  |
| 24 | `barcode-generator` | utilities | PASS | 44.33 | 2 | OK | INVALID_ARGUMENT |  |
| 25 | `base32-encode` | developer | PASS | 45.71 | 0 | OK | INVALID_ARGUMENT |  |
| 26 | `base64-decode` | developer | PASS | 42.62 | 0 | OK | INVALID_ARGUMENT |  |
| 27 | `base64-encode` | developer | PASS | 41.81 | 0 | OK | INVALID_ARGUMENT |  |
| 28 | `batch-crop-images` | image | PASS | 42.74 | 1 | OK | INVALID_ARGUMENT |  |
| 29 | `batch-image-processor` | image | PASS | 47.07 | 1 | OK | INVALID_ARGUMENT |  |
| 30 | `batch-rename-files` | file | PASS | 43.38 | 1 | OK | OK |  |
| 31 | `batch-resize-images` | image | PASS | 45.32 | 1 | OK | INVALID_ARGUMENT |  |
| 32 | `batch-rotate-images` | image | PASS | 40.0 | 1 | OK | INVALID_ARGUMENT |  |
| 33 | `bill-generator` | business | PASS | 75.07 | 2 | OK | OK |  |
| 34 | `bill-splitter` | utilities | PASS | 128.39 | 0 | OK | OK |  |
| 35 | `binaural-beats` | media | PASS | 47.44 | 1 | OK | OK |  |
| 36 | `blur-image` | image | PASS | 48.07 | 1 | OK | INVALID_ARGUMENT |  |
| 37 | `bmi-calculator` | utilities | PASS | 35.78 | 0 | OK | INVALID_ARGUMENT |  |
| 38 | `bmp-to-png` | image | PASS | 42.6 | 1 | OK | INVALID_ARGUMENT |  |
| 39 | `bold-unicode-text` | text | PASS | 44.99 | 0 | OK | INVALID_ARGUMENT |  |
| 40 | `break-even-calculator` | business | PASS | 41.97 | 0 | OK | INVALID_ARGUMENT |  |
| 41 | `browser-info` | developer | PASS | 46.36 | 0 | OK | UNSUPPORTED_FORMAT |  |
| 42 | `browser-mockup` | image | PASS | 119.54 | 1 | OK | INVALID_ARGUMENT |  |
| 43 | `bubble-unicode-text` | text | PASS | 41.24 | 0 | OK | INVALID_ARGUMENT |  |
| 44 | `cagr-calculator` | utilities | PASS | 40.52 | 0 | OK | INVALID_ARGUMENT |  |
| 45 | `caption-formatter` | social | PASS | 43.35 | 0 | OK | INVALID_ARGUMENT |  |
| 46 | `case-converter` | text | PASS | 43.28 | 0 | OK | INVALID_ARGUMENT |  |
| 47 | `change-pdf-password` | pdf | PASS | 52.35 | 1 | OK | INVALID_ARGUMENT |  |
| 48 | `character-counter` | text | PASS | 38.23 | 0 | OK | INVALID_ARGUMENT |  |
| 49 | `chmod-calculator` | developer | PASS | 38.68 | 0 | OK | OK |  |
| 50 | `chroma-key-image` | image | PASS | 39.43 | 1 | OK | INVALID_ARGUMENT |  |
| 51 | `cidr-splitter` | developer | PASS | 40.37 | 0 | OK | INVALID_ARGUMENT |  |
| 52 | `circle-crop-image` | image | PASS | 43.16 | 1 | OK | INVALID_ARGUMENT |  |
| 53 | `clean-csv` | data | PASS | 66.27 | 0 | OK | INVALID_ARGUMENT |  |
| 54 | `clean-text` | text | PASS | 61.98 | 0 | OK | INVALID_ARGUMENT |  |
| 55 | `clean-url` | developer | PASS | 65.4 | 0 | OK | INVALID_ARGUMENT |  |
| 56 | `code-snapshot` | developer | PASS | 129.12 | 1 | OK | OK |  |
| 57 | `collapse-whitespace` | text | PASS | 58.35 | 0 | OK | INVALID_ARGUMENT |  |
| 58 | `color-contrast-checker` | design | PASS | 42.48 | 0 | OK | OK |  |
| 59 | `color-palette-generator` | design | PASS | 110.38 | 2 | OK | OK |  |
| 60 | `color-picker` | design | PASS | 38.14 | 0 | OK | OK |  |
| 61 | `colorblindness-simulator` | image | PASS | 39.78 | 1 | OK | INVALID_ARGUMENT |  |
| 62 | `commission-calculator` | business | PASS | 80.7 | 0 | OK | OK |  |
| 63 | `commit-message-generator` | developer | PASS | 55.91 | 0 | OK | OK |  |
| 64 | `compare-files` | file | PASS | 55.32 | 0 | OK | INVALID_ARGUMENT |  |
| 65 | `compare-images` | image | PASS | 52.99 | 1 | OK | INVALID_ARGUMENT |  |
| 66 | `compare-json` | data | PASS | 52.58 | 0 | OK | INVALID_ARGUMENT |  |
| 67 | `compare-markdown` | text | PASS | 53.12 | 0 | OK | OK |  |
| 68 | `compare-pdf` | pdf | PASS | 73.49 | 0 | OK | INVALID_ARGUMENT |  |
| 69 | `compare-semver` | developer | PASS | 53.88 | 0 | OK | INVALID_ARGUMENT |  |
| 70 | `compare-text` | text | PASS | 55.33 | 0 | OK | OK |  |
| 71 | `compare-unit-price` | utilities | PASS | 49.73 | 0 | OK | INVALID_ARGUMENT |  |
| 72 | `compound-interest-calculator` | utilities | PASS | 54.59 | 0 | OK | OK |  |
| 73 | `compress-image` | image | PASS | 61.35 | 1 | OK | INVALID_ARGUMENT |  |
| 74 | `compress-pdf` | pdf | PASS | 58.28 | 1 | OK | INVALID_ARGUMENT |  |
| 75 | `contact-sheet-generator` | image | PASS | 81.4 | 1 | OK | INVALID_ARGUMENT |  |
| 76 | `conversion-rate-calculator` | business | PASS | 58.02 | 0 | OK | INVALID_ARGUMENT |  |
| 77 | `convert-image-format` | image | PASS | 137.8 | 1 | OK | INVALID_ARGUMENT |  |
| 78 | `count-pdf-pages` | pdf | PASS | 63.11 | 0 | OK | INVALID_ARGUMENT |  |
| 79 | `count-pdf-words` | pdf | PASS | 59.84 | 0 | OK | INVALID_ARGUMENT |  |
| 80 | `countdown-timer` | utilities | PASS | 63.38 | 0 | OK | OK |  |
| 81 | `cpc-calculator` | business | PASS | 59.62 | 0 | OK | INVALID_ARGUMENT |  |
| 82 | `cpm-calculator` | business | PASS | 56.68 | 0 | OK | INVALID_ARGUMENT |  |
| 83 | `create-zip` | file | PASS | 58.2 | 1 | OK | OK |  |
| 84 | `credit-note-generator` | business | PASS | 105.71 | 2 | OK | OK |  |
| 85 | `cron-explainer` | developer | PASS | 59.51 | 0 | OK | INVALID_ARGUMENT |  |
| 86 | `crop-image` | image | PASS | 60.17 | 1 | OK | INVALID_ARGUMENT |  |
| 87 | `crop-pdf-margins` | pdf | PASS | 63.3 | 1 | OK | INVALID_ARGUMENT |  |
| 88 | `css-border-radius-generator` | design | PASS | 65.59 | 0 | OK | OK |  |
| 89 | `css-box-shadow-generator` | design | PASS | 63.49 | 0 | OK | OK |  |
| 90 | `css-button-generator` | design | PASS | 62.76 | 0 | OK | OK |  |
| 91 | `css-clamp-generator` | developer | PASS | 60.12 | 0 | OK | OK |  |
| 92 | `css-glassmorphism-generator` | design | PASS | 64.89 | 0 | OK | OK |  |
| 93 | `css-gradient-generator` | design | PASS | 54.58 | 0 | OK | OK |  |
| 94 | `css-grid-calculator` | developer | PASS | 60.08 | 0 | OK | OK |  |
| 95 | `css-neobrutalism-generator` | design | PASS | 56.57 | 0 | OK | OK |  |
| 96 | `css-neumorphism-generator` | design | PASS | 59.93 | 0 | OK | OK |  |
| 97 | `css-pattern-background` | image | PASS | 61.43 | 0 | OK | OK |  |
| 98 | `css-playground` | developer | PASS | 54.64 | 1 | OK | INVALID_ARGUMENT |  |
| 99 | `css-text-shadow-generator` | design | PASS | 58.47 | 0 | OK | OK |  |
| 100 | `csv-chart-generator` | data | PASS | 116.88 | 2 | OK | INVALID_ARGUMENT |  |
| 101 | `csv-delimiter-converter` | data | PASS | 55.21 | 0 | OK | INVALID_ARGUMENT |  |
| 102 | `csv-editor` | data | PASS | 54.89 | 0 | OK | INVALID_ARGUMENT |  |
| 103 | `csv-to-json` | data | PASS | 54.72 | 0 | OK | INVALID_ARGUMENT |  |
| 104 | `csv-to-sql` | data | PASS | 58.31 | 0 | OK | INVALID_ARGUMENT |  |
| 105 | `csv-to-tsv` | data | PASS | 62.4 | 0 | OK | INVALID_ARGUMENT |  |
| 106 | `csv-viewer` | data | PASS | 56.5 | 0 | OK | INVALID_ARGUMENT |  |
| 107 | `ctr-calculator` | business | PASS | 56.47 | 0 | OK | INVALID_ARGUMENT |  |
| 108 | `curl-converter` | developer | PASS | 50.1 | 0 | OK | INVALID_ARGUMENT |  |
| 109 | `curl-generator` | developer | PASS | 55.36 | 0 | OK | INVALID_ARGUMENT |  |
| 110 | `current-unix-timestamp` | developer | PASS | 54.47 | 0 | OK | OK |  |
| 111 | `daily-calorie-calculator` | utilities | PASS | 50.99 | 0 | OK | OK |  |
| 112 | `data-size-converter` | utilities | PASS | 56.49 | 0 | OK | OK |  |
| 113 | `date-add-subtract` | utilities | PASS | 55.01 | 0 | OK | INVALID_ARGUMENT |  |
| 114 | `date-difference-calculator` | utilities | PASS | 51.72 | 0 | OK | INVALID_ARGUMENT |  |
| 115 | `decrypt-file` | file | PASS | 573.89 | 1 | OK | INVALID_ARGUMENT |  |
| 116 | `decrypt-text` | text | PASS | 1121.29 | 0 | OK | INVALID_ARGUMENT |  |
| 117 | `deduplicate-csv-rows` | data | PASS | 51.88 | 0 | OK | INVALID_ARGUMENT |  |
| 118 | `deduplicate-lines` | text | PASS | 54.92 | 0 | OK | INVALID_ARGUMENT |  |
| 119 | `delete-pdf-pages` | pdf | PASS | 87.06 | 1 | OK | INVALID_ARGUMENT |  |
| 120 | `descriptive-statistics` | data | PASS | 61.95 | 0 | OK | INVALID_ARGUMENT |  |
| 121 | `detect-file-type` | file | PASS | 53.15 | 0 | OK | INVALID_ARGUMENT |  |
| 122 | `dice-roller` | utilities | PASS | 51.9 | 0 | OK | OK |  |
| 123 | `directory-tree-viewer` | file | PASS | 50.49 | 0 | OK | OK |  |
| 124 | `discount-calculator` | utilities | PASS | 53.72 | 0 | OK | OK |  |
| 125 | `dtmf-tone-generator` | media | PASS | 61.92 | 1 | OK | OK |  |
| 126 | `duotone-image` | image | PASS | 57.2 | 1 | OK | INVALID_ARGUMENT |  |
| 127 | `duplicate-pdf-pages` | pdf | PASS | 67.29 | 1 | OK | INVALID_ARGUMENT |  |
| 128 | `duration-calculator` | utilities | PASS | 59.2 | 0 | OK | OK |  |
| 129 | `ean-barcode-generator` | utilities | PASS | 60.27 | 2 | OK | INVALID_ARGUMENT |  |
| 130 | `edge-detect-image` | image | PASS | 55.37 | 1 | OK | INVALID_ARGUMENT |  |
| 131 | `edit-pdf` | pdf | PASS | 134.7 | 1 | OK | INVALID_ARGUMENT |  |
| 132 | `electricity-bill-calculator` | utilities | PASS | 58.43 | 0 | OK | OK |  |
| 133 | `emboss-image` | image | PASS | 56.37 | 1 | OK | INVALID_ARGUMENT |  |
| 134 | `emi-calculator` | utilities | PASS | 58.0 | 0 | OK | INVALID_ARGUMENT |  |
| 135 | `encrypt-file` | file | PASS | 554.87 | 1 | OK | INVALID_ARGUMENT |  |
| 136 | `encrypt-text` | text | PASS | 1095.12 | 0 | OK | INVALID_ARGUMENT |  |
| 137 | `escape-json-string` | data | PASS | 50.87 | 0 | OK | INVALID_ARGUMENT |  |
| 138 | `event-countdown` | utilities | PASS | 51.81 | 0 | OK | OK |  |
| 139 | `expense-report-generator` | business | PASS | 92.36 | 2 | OK | OK |  |
| 140 | `exponent-calculator` | utilities | PASS | 58.26 | 0 | OK | OK |  |
| 141 | `extract-emails` | text | PASS | 55.39 | 0 | OK | INVALID_ARGUMENT |  |
| 142 | `extract-gif-frames` | image | PASS | 59.12 | 1 | OK | INVALID_ARGUMENT |  |
| 143 | `extract-hashtags` | text | PASS | 57.86 | 0 | OK | INVALID_ARGUMENT |  |
| 144 | `extract-image-palette` | image | PASS | 64.09 | 1 | OK | INVALID_ARGUMENT |  |
| 145 | `extract-markdown-links` | text | PASS | 59.32 | 0 | OK | INVALID_ARGUMENT |  |
| 146 | `extract-mentions` | text | PASS | 53.07 | 0 | OK | INVALID_ARGUMENT |  |
| 147 | `extract-numbers` | text | PASS | 53.19 | 0 | OK | INVALID_ARGUMENT |  |
| 148 | `extract-pdf-images` | pdf | PASS | 56.45 | 0 | OK | INVALID_ARGUMENT |  |
| 149 | `extract-pdf-pages` | pdf | PASS | 62.83 | 1 | OK | INVALID_ARGUMENT |  |
| 150 | `extract-phone-numbers` | text | PASS | 58.7 | 0 | OK | INVALID_ARGUMENT |  |
| 151 | `extract-signature` | image | PASS | 52.53 | 1 | OK | INVALID_ARGUMENT |  |
| 152 | `extract-urls` | text | PASS | 60.11 | 0 | OK | INVALID_ARGUMENT |  |
| 153 | `extract-video-frames` | media | PASS | 62.82 | 2 | OK | UNSUPPORTED_CODEC |  |
| 154 | `extract-zip` | file | PASS | 55.86 | 0 | OK | INVALID_ARGUMENT |  |
| 155 | `factorial-calculator` | utilities | PASS | 53.12 | 0 | OK | OK |  |
| 156 | `fancy-text-generator` | text | PASS | 56.19 | 0 | OK | INVALID_ARGUMENT |  |
| 157 | `favicon-generator` | image | PASS | 243.48 | 10 | OK | INVALID_ARGUMENT |  |
| 158 | `fetch-code-generator` | developer | PASS | 52.82 | 0 | OK | INVALID_ARGUMENT |  |
| 159 | `file-hash-calculator` | developer | PASS | 49.26 | 0 | OK | INVALID_ARGUMENT |  |
| 160 | `film-grain-image` | image | PASS | 54.75 | 1 | OK | INVALID_ARGUMENT |  |
| 161 | `find-and-replace` | text | PASS | 59.45 | 0 | OK | INVALID_ARGUMENT |  |
| 162 | `find-duplicate-files` | file | PASS | 54.47 | 0 | OK | OK |  |
| 163 | `find-duplicate-words` | text | PASS | 57.54 | 0 | OK | INVALID_ARGUMENT |  |
| 164 | `find-repeated-phrases` | text | PASS | 83.29 | 0 | OK | INVALID_ARGUMENT |  |
| 165 | `flatten-json` | data | PASS | 56.21 | 0 | OK | INVALID_ARGUMENT |  |
| 166 | `flatten-pdf` | pdf | PASS | 77.26 | 1 | OK | INVALID_ARGUMENT |  |
| 167 | `flip-image` | image | PASS | 53.98 | 1 | OK | INVALID_ARGUMENT |  |
| 168 | `fluid-typography-calculator` | design | PASS | 58.38 | 0 | OK | OK |  |
| 169 | `font-inspector` | design | PASS | 70.98 | 0 | OK | INVALID_ARGUMENT |  |
| 170 | `font-pairing` | design | PASS | 65.96 | 0 | OK | OK |  |
| 171 | `format-css` | developer | PASS | 57.32 | 0 | OK | INVALID_ARGUMENT |  |
| 172 | `format-csv` | data | PASS | 56.17 | 0 | OK | INVALID_ARGUMENT |  |
| 173 | `format-html` | developer | PASS | 58.99 | 0 | OK | INVALID_ARGUMENT |  |
| 174 | `format-json` | data | PASS | 51.53 | 0 | OK | INVALID_ARGUMENT |  |
| 175 | `format-markdown` | text | PASS | 56.12 | 0 | OK | INVALID_ARGUMENT |  |
| 176 | `format-sql` | developer | PASS | 58.96 | 0 | OK | INVALID_ARGUMENT |  |
| 177 | `format-xml` | developer | PASS | 56.81 | 0 | OK | INVALID_ARGUMENT |  |
| 178 | `format-yaml` | developer | PASS | 53.14 | 0 | OK | INVALID_ARGUMENT |  |
| 179 | `fraction-calculator` | utilities | PASS | 55.56 | 0 | OK | OK |  |
| 180 | `freelance-rate-calculator` | utilities | PASS | 67.84 | 0 | OK | OK |  |
| 181 | `frequency-sweep` | media | PASS | 108.44 | 1 | OK | OK |  |
| 182 | `fuel-cost-calculator` | utilities | PASS | 66.73 | 0 | OK | OK |  |
| 183 | `gamma-adjust-image` | image | PASS | 66.83 | 1 | OK | INVALID_ARGUMENT |  |
| 184 | `gcd-lcm-calculator` | utilities | PASS | 52.34 | 0 | OK | OK |  |
| 185 | `gif-to-png` | image | PASS | 60.69 | 1 | OK | INVALID_ARGUMENT |  |
| 186 | `git-branch-namer` | developer | PASS | 59.49 | 0 | OK | OK |  |
| 187 | `git-cheatsheet` | developer | PASS | 64.41 | 0 | OK | OK |  |
| 188 | `github-url-parser` | developer | PASS | 53.98 | 0 | OK | INVALID_ARGUMENT |  |
| 189 | `gitignore-generator` | developer | PASS | 58.48 | 0 | OK | OK |  |
| 190 | `golden-ratio-calculator` | developer | PASS | 56.15 | 0 | OK | OK |  |
| 191 | `gradient-wallpaper-generator` | image | PASS | 59.58 | 1 | OK | OK |  |
| 192 | `grain-background-generator` | design | PASS | 56.04 | 1 | OK | OK |  |
| 193 | `grayscale-image` | image | PASS | 55.38 | 1 | OK | INVALID_ARGUMENT |  |
| 194 | `gross-net-salary-calculator` | utilities | PASS | 68.11 | 0 | OK | OK |  |
| 195 | `halftone-image` | image | PASS | 63.11 | 1 | OK | INVALID_ARGUMENT |  |
| 196 | `handle-empty-csv-cells` | data | PASS | 52.34 | 0 | OK | INVALID_ARGUMENT |  |
| 197 | `hash-generator` | developer | PASS | 59.73 | 0 | OK | OK |  |
| 198 | `hashtag-generator` | social | PASS | 55.13 | 0 | OK | INVALID_ARGUMENT |  |
| 199 | `hex-to-text` | developer | PASS | 57.31 | 0 | OK | INVALID_ARGUMENT |  |
| 200 | `hex-viewer` | developer | PASS | 53.38 | 0 | OK | INVALID_ARGUMENT |  |
| 201 | `hourly-invoice-generator` | business | PASS | 97.44 | 2 | OK | OK |  |
| 202 | `html-entity-decode` | developer | PASS | 60.78 | 0 | OK | INVALID_ARGUMENT |  |
| 203 | `html-entity-encode` | developer | PASS | 57.69 | 0 | OK | INVALID_ARGUMENT |  |
| 204 | `html-to-markdown` | text | PASS | 63.02 | 0 | OK | INVALID_ARGUMENT |  |
| 205 | `html-to-pdf` | pdf | PASS | 147.53 | 1 | OK | OK |  |
| 206 | `http-header-lookup` | developer | PASS | 58.31 | 0 | OK | OK |  |
| 207 | `http-request` | developer | PASS | 55.61 | 0 | NETWORK_DENIED | INVALID_ARGUMENT | expected SSRF block (NETWORK_DENIED): cleartext http:// scheme denied for `127.0.0.1` |
| 208 | `http-status-lookup` | developer | PASS | 53.95 | 0 | OK | OK |  |
| 209 | `httpie-generator` | developer | PASS | 65.86 | 0 | OK | INVALID_ARGUMENT |  |
| 210 | `hue-rotate-image` | image | PASS | 63.49 | 1 | OK | INVALID_ARGUMENT |  |
| 211 | `image-color-picker` | image | PASS | 67.23 | 0 | OK | INVALID_ARGUMENT |  |
| 212 | `image-dimensions-viewer` | image | PASS | 55.19 | 0 | OK | INVALID_ARGUMENT |  |
| 213 | `image-editor` | image | PASS | 65.51 | 1 | OK | INVALID_ARGUMENT |  |
| 214 | `image-effects` | image | PASS | 67.81 | 1 | OK | INVALID_ARGUMENT |  |
| 215 | `image-exif-viewer` | security | PASS | 61.04 | 0 | OK | INVALID_ARGUMENT |  |
| 216 | `image-filters` | image | PASS | 57.05 | 1 | OK | INVALID_ARGUMENT |  |
| 217 | `image-metadata-viewer` | image | PASS | 59.18 | 0 | OK | INVALID_ARGUMENT |  |
| 218 | `image-to-ascii` | image | PASS | 71.28 | 0 | OK | INVALID_ARGUMENT |  |
| 219 | `image-to-base64` | image | PASS | 71.73 | 0 | OK | INVALID_ARGUMENT |  |
| 220 | `image-to-ico` | image | PASS | 220.06 | 1 | OK | INVALID_ARGUMENT |  |
| 221 | `image-viewer` | image | PASS | 75.28 | 1 | OK | INVALID_ARGUMENT |  |
| 222 | `images-to-gif` | image | PASS | 65.45 | 1 | OK | INVALID_ARGUMENT |  |
| 223 | `images-to-pdf` | image | PASS | 71.95 | 1 | OK | INVALID_ARGUMENT |  |
| 224 | `inflation-calculator` | utilities | PASS | 60.46 | 0 | OK | OK |  |
| 225 | `inspect-file` | file | PASS | 60.41 | 0 | OK | INVALID_ARGUMENT |  |
| 226 | `instagram-line-breaks` | social | PASS | 63.06 | 0 | OK | INVALID_ARGUMENT |  |
| 227 | `instagram-post-image` | social | PASS | 587.42 | 1 | OK | OK |  |
| 228 | `instagram-story-image` | social | PASS | 1273.92 | 1 | OK | OK |  |
| 229 | `interleave-pdf-pages` | pdf | PASS | 71.74 | 1 | OK | INVALID_ARGUMENT |  |
| 230 | `invert-image-colors` | image | PASS | 58.81 | 1 | OK | INVALID_ARGUMENT |  |
| 231 | `ip-address-converter` | developer | PASS | 58.79 | 0 | OK | INVALID_ARGUMENT |  |
| 232 | `ip-range-to-cidr` | developer | PASS | 57.9 | 0 | OK | INVALID_ARGUMENT |  |
| 233 | `ipv4-subnet-calculator` | developer | PASS | 61.2 | 0 | OK | INVALID_ARGUMENT |  |
| 234 | `ipv6-calculator` | developer | PASS | 54.46 | 0 | OK | INVALID_ARGUMENT |  |
| 235 | `iso-8601-formatter` | utilities | PASS | 64.28 | 0 | OK | OK |  |
| 236 | `italic-unicode-text` | text | PASS | 63.01 | 0 | OK | INVALID_ARGUMENT |  |
| 237 | `javascript-runner` | developer | PASS | 62.37 | 1 | OK | INVALID_ARGUMENT |  |
| 238 | `jpg-to-png` | image | PASS | 58.9 | 1 | OK | INVALID_ARGUMENT |  |
| 239 | `jpg-to-webp` | image | PASS | 63.44 | 1 | OK | INVALID_ARGUMENT |  |
| 240 | `json-schema-validator` | data | PASS | 57.59 | 0 | OK | INVALID_ARGUMENT |  |
| 241 | `json-studio` | data | PASS | 54.78 | 0 | OK | INVALID_ARGUMENT |  |
| 242 | `json-to-csv` | data | PASS | 58.21 | 0 | OK | INVALID_ARGUMENT |  |
| 243 | `json-to-sql` | data | PASS | 61.74 | 0 | OK | INVALID_ARGUMENT |  |
| 244 | `json-to-typescript` | data | PASS | 58.66 | 0 | OK | INVALID_ARGUMENT |  |
| 245 | `json-tree-viewer` | data | PASS | 59.77 | 0 | OK | INVALID_ARGUMENT |  |
| 246 | `jsonpath-query` | data | PASS | 53.78 | 0 | OK | INVALID_ARGUMENT |  |
| 247 | `jwt-decode` | developer | PASS | 55.54 | 0 | OK | INVALID_ARGUMENT |  |
| 248 | `jwt-generator` | developer | PASS | 56.38 | 0 | OK | INVALID_ARGUMENT |  |
| 249 | `jwt-security-checker` | security | PASS | 59.3 | 0 | OK | INVALID_ARGUMENT |  |
| 250 | `keyboard-tester` | developer | PASS | 56.45 | 0 | OK | UNSUPPORTED_FORMAT |  |
| 251 | `keypair-generator` | developer | PASS | 63.84 | 0 | OK | OK |  |
| 252 | `laptop-mockup` | image | PASS | 148.95 | 1 | OK | INVALID_ARGUMENT |  |
| 253 | `length-converter` | utilities | PASS | 58.57 | 0 | OK | OK |  |
| 254 | `line-counter` | text | PASS | 58.16 | 0 | OK | INVALID_ARGUMENT |  |
| 255 | `linkedin-banner-image` | social | PASS | 633.52 | 1 | OK | OK |  |
| 256 | `linkedin-post-image` | social | PASS | 469.09 | 1 | OK | OK |  |
| 257 | `list-zip-contents` | file | PASS | 72.06 | 0 | OK | INVALID_ARGUMENT |  |
| 258 | `loan-interest-calculator` | utilities | PASS | 69.88 | 0 | OK | INVALID_ARGUMENT |  |
| 259 | `logarithm-calculator` | utilities | PASS | 58.02 | 0 | OK | INVALID_ARGUMENT |  |
| 260 | `lorem-ipsum-generator` | text | PASS | 55.68 | 0 | OK | OK |  |
| 261 | `macos-window-frame` | image | PASS | 133.31 | 1 | OK | INVALID_ARGUMENT |  |
| 262 | `manage-pdf-pages` | pdf | PASS | 68.48 | 1 | OK | INVALID_ARGUMENT |  |
| 263 | `markdown-editor` | text | PASS | 58.67 | 0 | OK | INVALID_ARGUMENT |  |
| 264 | `markdown-preview` | text | PASS | 66.74 | 0 | OK | INVALID_ARGUMENT |  |
| 265 | `markdown-to-html` | text | PASS | 66.06 | 0 | OK | INVALID_ARGUMENT |  |
| 266 | `markdown-to-pdf` | pdf | PASS | 144.9 | 1 | OK | OK |  |
| 267 | `markdown-toc-generator` | text | PASS | 57.4 | 0 | OK | INVALID_ARGUMENT |  |
| 268 | `markup-calculator` | business | PASS | 78.64 | 0 | OK | INVALID_ARGUMENT |  |
| 269 | `mass-converter` | utilities | PASS | 66.2 | 0 | OK | OK |  |
| 270 | `meme-generator` | image | PASS | 171.84 | 1 | OK | INVALID_ARGUMENT |  |
| 271 | `merge-csv-columns` | data | PASS | 59.0 | 0 | OK | INVALID_ARGUMENT |  |
| 272 | `merge-images` | image | PASS | 56.61 | 1 | OK | INVALID_ARGUMENT |  |
| 273 | `merge-pdf` | pdf | PASS | 59.46 | 1 | OK | INVALID_ARGUMENT |  |
| 274 | `mesh-gradient-generator` | image | PASS | 70.66 | 1 | OK | OK |  |
| 275 | `metronome` | utilities | PASS | 66.12 | 1 | OK | OK |  |
| 276 | `mime-type-lookup` | developer | PASS | 57.27 | 0 | OK | OK |  |
| 277 | `minify-css` | developer | PASS | 48.69 | 0 | OK | INVALID_ARGUMENT |  |
| 278 | `minify-html` | developer | PASS | 70.61 | 0 | OK | INVALID_ARGUMENT |  |
| 279 | `minify-json` | data | PASS | 55.75 | 0 | OK | INVALID_ARGUMENT |  |
| 280 | `minify-sql` | developer | PASS | 54.44 | 0 | OK | INVALID_ARGUMENT |  |
| 281 | `mock-csv-generator` | data | PASS | 53.86 | 0 | OK | OK |  |
| 282 | `mock-data-generator` | data | PASS | 66.51 | 0 | OK | OK |  |
| 283 | `mock-json-generator` | developer | PASS | 60.12 | 0 | OK | OK |  |
| 284 | `modulo-calculator` | utilities | PASS | 59.09 | 0 | OK | OK |  |
| 285 | `morse-code` | developer | PASS | 54.67 | 0 | OK | INVALID_ARGUMENT |  |
| 286 | `mortgage-calculator` | utilities | PASS | 60.08 | 0 | OK | INVALID_ARGUMENT |  |
| 287 | `nanoid-generator` | developer | PASS | 81.59 | 0 | OK | OK |  |
| 288 | `noise-generator` | utilities | PASS | 58.85 | 1 | OK | OK |  |
| 289 | `noise-texture-generator` | image | PASS | 62.94 | 1 | OK | OK |  |
| 290 | `number-base-converter` | developer | PASS | 55.86 | 0 | OK | OK |  |
| 291 | `number-lines` | text | PASS | 64.03 | 0 | OK | INVALID_ARGUMENT |  |
| 292 | `number-pdf-pages` | pdf | PASS | 152.62 | 1 | OK | INVALID_ARGUMENT |  |
| 293 | `number-to-words` | utilities | PASS | 64.29 | 0 | OK | OK |  |
| 294 | `og-image-generator` | developer | PASS | 391.12 | 1 | OK | OK |  |
| 295 | `optimize-svg` | design | PASS | 51.26 | 0 | OK | INVALID_ARGUMENT |  |
| 296 | `optimize-web-image` | image | PASS | 59.61 | 1 | OK | INVALID_ARGUMENT |  |
| 297 | `packing-slip-generator` | business | PASS | 104.71 | 2 | OK | OK |  |
| 298 | `paragraph-counter` | text | PASS | 54.45 | 0 | OK | INVALID_ARGUMENT |  |
| 299 | `passphrase-generator` | security | PASS | 62.66 | 0 | OK | OK |  |
| 300 | `password-generator` | utilities | PASS | 54.12 | 0 | OK | OK |  |
| 301 | `pdf-attachments` | pdf | PASS | 76.71 | 0 | OK | INVALID_ARGUMENT |  |
| 302 | `pdf-bates-numbering` | pdf | PASS | 157.77 | 1 | OK | INVALID_ARGUMENT |  |
| 303 | `pdf-booklet-imposition` | pdf | PASS | 66.45 | 1 | OK | INVALID_ARGUMENT |  |
| 304 | `pdf-color-inspector` | pdf | PASS | 61.28 | 0 | OK | INVALID_ARGUMENT |  |
| 305 | `pdf-date-stamp` | pdf | PASS | 167.61 | 1 | OK | INVALID_ARGUMENT |  |
| 306 | `pdf-font-inspector` | pdf | PASS | 57.71 | 0 | OK | INVALID_ARGUMENT |  |
| 307 | `pdf-header-footer` | pdf | PASS | 178.13 | 1 | OK | INVALID_ARGUMENT |  |
| 308 | `pdf-nup-layout` | pdf | PASS | 81.66 | 1 | OK | INVALID_ARGUMENT |  |
| 309 | `pdf-object-inspector` | pdf | PASS | 108.71 | 0 | OK | INVALID_ARGUMENT |  |
| 310 | `pdf-page-dimensions` | pdf | PASS | 61.4 | 0 | OK | INVALID_ARGUMENT |  |
| 311 | `pdf-presenter` | pdf | PASS | 64.33 | 0 | OK | INVALID_ARGUMENT |  |
| 312 | `pdf-reader` | pdf | PASS | 68.53 | 0 | OK | INVALID_ARGUMENT |  |
| 313 | `pdf-size-analyzer` | pdf | PASS | 71.08 | 0 | OK | INVALID_ARGUMENT |  |
| 314 | `pdf-structure-inspector` | pdf | PASS | 57.22 | 0 | OK | INVALID_ARGUMENT |  |
| 315 | `pdf-to-html` | pdf | PASS | 67.33 | 1 | OK | INVALID_ARGUMENT |  |
| 316 | `pdf-to-images` | image | PASS | 469.32 | 1 | OK | INVALID_ARGUMENT |  |
| 317 | `pdf-to-jpg` | pdf | PASS | 232.53 | 1 | OK | INVALID_ARGUMENT |  |
| 318 | `pdf-to-png` | pdf | PASS | 167.54 | 1 | OK | INVALID_ARGUMENT |  |
| 319 | `pdf-to-text` | pdf | PASS | 87.89 | 0 | OK | INVALID_ARGUMENT |  |
| 320 | `pdf-to-webp` | pdf | PASS | 213.18 | 1 | OK | INVALID_ARGUMENT |  |
| 321 | `pdf-toolkit` | pdf | PASS | 82.83 | 0 | OK | INVALID_ARGUMENT |  |
| 322 | `pdf-version-checker` | pdf | PASS | 58.69 | 0 | OK | INVALID_ARGUMENT |  |
| 323 | `pencil-sketch-image` | image | PASS | 64.56 | 1 | OK | INVALID_ARGUMENT |  |
| 324 | `percentage-calculator` | utilities | PASS | 55.53 | 0 | OK | INVALID_ARGUMENT |  |
| 325 | `percentage-change-calculator` | utilities | PASS | 67.23 | 0 | OK | INVALID_ARGUMENT |  |
| 326 | `percentile-calculator` | data | PASS | 60.19 | 0 | OK | INVALID_ARGUMENT |  |
| 327 | `phone-mockup` | image | PASS | 130.2 | 1 | OK | INVALID_ARGUMENT |  |
| 328 | `pin-generator` | security | PASS | 69.5 | 0 | OK | OK |  |
| 329 | `pixel-art-drawer` | image | PASS | 64.68 | 2 | OK | OK |  |
| 330 | `pixelate-image` | image | PASS | 59.66 | 1 | OK | INVALID_ARGUMENT |  |
| 331 | `placeholder-image-generator` | image | PASS | 161.67 | 2 | OK | OK |  |
| 332 | `plain-text-normalizer` | text | PASS | 70.93 | 0 | OK | INVALID_ARGUMENT |  |
| 333 | `png-to-jpg` | image | PASS | 61.42 | 1 | OK | INVALID_ARGUMENT |  |
| 334 | `png-to-webp` | image | PASS | 74.22 | 1 | OK | INVALID_ARGUMENT |  |
| 335 | `pomodoro-timer` | utilities | PASS | 71.25 | 0 | OK | OK |  |
| 336 | `posterize-image` | image | PASS | 63.63 | 1 | OK | INVALID_ARGUMENT |  |
| 337 | `powerpoint-to-pdf` | pdf | PASS | 145.23 | 1 | OK | INVALID_ARGUMENT |  |
| 338 | `prime-checker` | utilities | PASS | 68.61 | 0 | OK | OK |  |
| 339 | `print-dpi-calculator` | design | PASS | 58.08 | 0 | OK | OK |  |
| 340 | `pro-qr-generator` | utilities | PASS | 279.91 | 6 | OK | INVALID_ARGUMENT |  |
| 341 | `profit-margin-calculator` | business | PASS | 60.36 | 0 | OK | INVALID_ARGUMENT |  |
| 342 | `proforma-invoice-generator` | business | PASS | 92.72 | 2 | OK | OK |  |
| 343 | `protect-pdf` | pdf | PASS | 66.77 | 1 | OK | INVALID_ARGUMENT |  |
| 344 | `purchase-order-generator` | business | PASS | 103.86 | 2 | OK | OK |  |
| 345 | `px-to-rem` | developer | PASS | 56.02 | 0 | OK | OK |  |
| 346 | `px-to-vw` | developer | PASS | 62.48 | 0 | OK | OK |  |
| 347 | `qr-barcode-scanner` | utilities | PASS | 68.77 | 0 | OK | INVALID_ARGUMENT |  |
| 348 | `qr-generator` | utilities | PASS | 181.57 | 2 | OK | OK |  |
| 349 | `quadratic-equation-solver` | utilities | PASS | 57.6 | 0 | OK | OK |  |
| 350 | `query-string-builder` | developer | PASS | 61.4 | 0 | OK | OK |  |
| 351 | `query-string-parser` | developer | PASS | 63.71 | 0 | OK | INVALID_ARGUMENT |  |
| 352 | `quote-generator` | business | PASS | 109.15 | 2 | OK | OK |  |
| 353 | `random-base64` | security | PASS | 73.13 | 0 | OK | OK |  |
| 354 | `random-color-generator` | utilities | PASS | 80.19 | 0 | OK | OK |  |
| 355 | `random-hex` | security | PASS | 56.9 | 0 | OK | OK |  |
| 356 | `random-name-generator` | utilities | PASS | 58.85 | 0 | OK | OK |  |
| 357 | `random-number-generator` | utilities | PASS | 62.8 | 0 | OK | OK |  |
| 358 | `random-string-generator` | developer | PASS | 50.48 | 0 | OK | OK |  |
| 359 | `random-wheel` | utilities | PASS | 47.17 | 0 | OK | INVALID_ARGUMENT |  |
| 360 | `ratio-calculator` | utilities | PASS | 58.25 | 0 | OK | INVALID_ARGUMENT |  |
| 361 | `reading-time-estimator` | text | PASS | 59.24 | 0 | OK | INVALID_ARGUMENT |  |
| 362 | `receipt-generator` | business | PASS | 82.49 | 2 | OK | OK |  |
| 363 | `redact-image` | image | PASS | 53.75 | 1 | OK | INVALID_ARGUMENT |  |
| 364 | `redact-pdf` | pdf | PASS | 61.2 | 1 | OK | INVALID_ARGUMENT |  |
| 365 | `redact-sensitive-data` | text | PASS | 61.45 | 0 | OK | INVALID_ARGUMENT |  |
| 366 | `regex-escape` | developer | PASS | 55.42 | 0 | OK | INVALID_ARGUMENT |  |
| 367 | `regex-extractor` | developer | PASS | 48.64 | 0 | OK | INVALID_ARGUMENT |  |
| 368 | `regex-library` | developer | PASS | 45.53 | 0 | OK | OK |  |
| 369 | `regex-splitter` | developer | PASS | 53.81 | 0 | OK | INVALID_ARGUMENT |  |
| 370 | `regex-tester` | developer | PASS | 55.11 | 0 | OK | INVALID_ARGUMENT |  |
| 371 | `relative-time-formatter` | utilities | PASS | 52.65 | 0 | OK | OK |  |
| 372 | `remove-blank-lines` | text | PASS | 59.03 | 0 | OK | INVALID_ARGUMENT |  |
| 373 | `remove-blank-pdf-pages` | pdf | PASS | 156.56 | 1 | OK | INVALID_ARGUMENT |  |
| 374 | `remove-image-background` | image | PASS | 49.03 | 1 | OK | INVALID_ARGUMENT |  |
| 375 | `remove-image-exif` | security | PASS | 48.99 | 1 | OK | INVALID_ARGUMENT |  |
| 376 | `remove-image-metadata` | image | PASS | 53.63 | 1 | OK | INVALID_ARGUMENT |  |
| 377 | `remove-pdf-metadata` | pdf | PASS | 55.18 | 1 | OK | INVALID_ARGUMENT |  |
| 378 | `remove-white-background` | image | PASS | 55.38 | 1 | OK | INVALID_ARGUMENT |  |
| 379 | `reorder-pdf-pages` | pdf | PASS | 62.1 | 1 | OK | INVALID_ARGUMENT |  |
| 380 | `resize-image` | image | PASS | 52.09 | 1 | OK | INVALID_ARGUMENT |  |
| 381 | `resize-pdf-pages` | pdf | PASS | 57.89 | 1 | OK | INVALID_ARGUMENT |  |
| 382 | `resolution-calculator` | utilities | PASS | 51.81 | 0 | OK | OK |  |
| 383 | `restrict-pdf-permissions` | pdf | PASS | 57.65 | 1 | OK | INVALID_ARGUMENT |  |
| 384 | `revenue-forecast-calculator` | business | PASS | 49.36 | 0 | OK | OK |  |
| 385 | `reverse-lines` | text | PASS | 48.82 | 0 | OK | INVALID_ARGUMENT |  |
| 386 | `reverse-pdf-pages` | pdf | PASS | 52.22 | 1 | OK | INVALID_ARGUMENT |  |
| 387 | `roas-calculator` | business | PASS | 50.19 | 0 | OK | INVALID_ARGUMENT |  |
| 388 | `roi-calculator` | utilities | PASS | 47.79 | 0 | OK | INVALID_ARGUMENT |  |
| 389 | `roman-numeral-converter` | utilities | PASS | 54.58 | 0 | OK | INVALID_ARGUMENT |  |
| 390 | `rot13-cipher` | developer | PASS | 50.44 | 0 | OK | INVALID_ARGUMENT |  |
| 391 | `rotate-image` | image | PASS | 67.58 | 1 | OK | INVALID_ARGUMENT |  |
| 392 | `rotate-pdf-pages` | pdf | PASS | 55.6 | 1 | OK | INVALID_ARGUMENT |  |
| 393 | `round-image-corners` | image | PASS | 45.51 | 1 | OK | INVALID_ARGUMENT |  |
| 394 | `rsa-key-generator` | developer | PASS | 591.6 | 0 | OK | OK |  |
| 395 | `rule-of-72-calculator` | utilities | PASS | 53.66 | 0 | OK | INVALID_ARGUMENT |  |
| 396 | `rule-of-three-calculator` | utilities | PASS | 54.22 | 0 | OK | INVALID_ARGUMENT |  |
| 397 | `running-pace-calculator` | utilities | PASS | 52.09 | 0 | OK | INVALID_ARGUMENT |  |
| 398 | `sales-invoice-generator` | business | PASS | 87.7 | 2 | OK | OK |  |
| 399 | `savings-goal-calculator` | utilities | PASS | 49.55 | 0 | OK | INVALID_ARGUMENT |  |
| 400 | `scientific-calculator` | utilities | PASS | 42.51 | 0 | OK | INVALID_ARGUMENT |  |
| 401 | `screen-recorder` | media | PASS | 50.64 | 1 | OK | UNSUPPORTED_FORMAT |  |
| 402 | `screenshot-studio` | image | PASS | 126.7 | 1 | OK | INVALID_ARGUMENT |  |
| 403 | `script-unicode-text` | text | PASS | 45.32 | 0 | OK | INVALID_ARGUMENT |  |
| 404 | `secret-key-generator` | developer | PASS | 50.34 | 0 | OK | OK |  |
| 405 | `semver-parser` | developer | PASS | 42.88 | 0 | OK | INVALID_ARGUMENT |  |
| 406 | `sentence-counter` | text | PASS | 47.72 | 0 | OK | INVALID_ARGUMENT |  |
| 407 | `sepia-image` | image | PASS | 53.55 | 1 | OK | INVALID_ARGUMENT |  |
| 408 | `sharpen-image` | image | PASS | 56.2 | 1 | OK | INVALID_ARGUMENT |  |
| 409 | `show-whitespace` | developer | PASS | 52.09 | 0 | OK | INVALID_ARGUMENT |  |
| 410 | `shuffle-lines` | text | PASS | 44.96 | 0 | OK | INVALID_ARGUMENT |  |
| 411 | `sign-pdf` | pdf | PASS | 142.99 | 1 | OK | INVALID_ARGUMENT |  |
| 412 | `simple-interest-calculator` | utilities | PASS | 50.22 | 0 | OK | OK |  |
| 413 | `simulate-image-colorblindness` | image | PASS | 52.42 | 1 | OK | INVALID_ARGUMENT |  |
| 414 | `sip-calculator` | utilities | PASS | 53.06 | 0 | OK | OK |  |
| 415 | `small-caps-text` | text | PASS | 70.08 | 0 | OK | INVALID_ARGUMENT |  |
| 416 | `smart-quotes` | text | PASS | 78.14 | 0 | OK | INVALID_ARGUMENT |  |
| 417 | `snapshot-pdf-page` | pdf | PASS | 160.51 | 1 | OK | INVALID_ARGUMENT |  |
| 418 | `social-character-counter` | social | PASS | 55.61 | 0 | OK | INVALID_ARGUMENT |  |
| 419 | `social-image-designer` | social | PASS | 433.49 | 1 | OK | OK |  |
| 420 | `social-image-resizer` | social | PASS | 60.47 | 1 | OK | INVALID_ARGUMENT |  |
| 421 | `solarize-image` | image | PASS | 52.35 | 1 | OK | INVALID_ARGUMENT |  |
| 422 | `sort-json-keys` | data | PASS | 61.22 | 0 | OK | INVALID_ARGUMENT |  |
| 423 | `sort-lines` | text | PASS | 46.33 | 0 | OK | INVALID_ARGUMENT |  |
| 424 | `spacing-scale-calculator` | design | PASS | 45.39 | 0 | OK | OK |  |
| 425 | `speed-converter` | utilities | PASS | 43.32 | 0 | OK | OK |  |
| 426 | `split-csv-column` | data | PASS | 46.58 | 0 | OK | INVALID_ARGUMENT |  |
| 427 | `split-image-grid` | image | PASS | 46.01 | 9 | OK | INVALID_ARGUMENT |  |
| 428 | `split-pdf` | pdf | PASS | 51.27 | 1 | OK | INVALID_ARGUMENT |  |
| 429 | `split-pdf-odd-even` | pdf | PASS | 51.92 | 1 | OK | INVALID_ARGUMENT |  |
| 430 | `sprite-sheet-generator` | image | PASS | 52.51 | 3 | OK | INVALID_ARGUMENT |  |
| 431 | `sql-in-clause-generator` | developer | PASS | 50.1 | 0 | OK | OK |  |
| 432 | `sql-insert-generator` | developer | PASS | 49.52 | 0 | OK | OK |  |
| 433 | `ssh-key-generator` | developer | PASS | 56.45 | 0 | OK | OK |  |
| 434 | `standard-deviation-calculator` | data | PASS | 54.91 | 0 | OK | INVALID_ARGUMENT |  |
| 435 | `stitch-images-horizontal` | image | PASS | 52.55 | 1 | OK | INVALID_ARGUMENT |  |
| 436 | `stitch-images-vertical` | image | PASS | 45.69 | 1 | OK | INVALID_ARGUMENT |  |
| 437 | `stopwatch` | utilities | PASS | 48.12 | 0 | OK | OK |  |
| 438 | `strikethrough-text` | text | PASS | 56.42 | 0 | OK | INVALID_ARGUMENT |  |
| 439 | `strip-html-tags` | text | PASS | 51.87 | 0 | OK | INVALID_ARGUMENT |  |
| 440 | `strip-utm-params` | developer | PASS | 46.19 | 0 | OK | INVALID_ARGUMENT |  |
| 441 | `svg-blob-generator` | design | PASS | 45.44 | 1 | OK | OK |  |
| 442 | `svg-converter` | design | PASS | 101.78 | 1 | OK | INVALID_ARGUMENT |  |
| 443 | `svg-pattern-generator` | image | PASS | 103.46 | 2 | OK | OK |  |
| 444 | `svg-to-png` | image | PASS | 97.82 | 1 | OK | INVALID_ARGUMENT |  |
| 445 | `temperature-converter` | utilities | PASS | 46.93 | 0 | OK | OK |  |
| 446 | `text-analyzer` | text | PASS | 51.93 | 0 | OK | INVALID_ARGUMENT |  |
| 447 | `text-binary-converter` | developer | PASS | 44.9 | 0 | OK | INVALID_ARGUMENT |  |
| 448 | `text-diff` | developer | PASS | 46.63 | 0 | OK | OK |  |
| 449 | `text-favicon-generator` | image | PASS | 212.76 | 10 | OK | OK |  |
| 450 | `text-octal-converter` | developer | PASS | 38.31 | 0 | OK | INVALID_ARGUMENT |  |
| 451 | `text-to-hex` | developer | PASS | 41.91 | 0 | OK | INVALID_ARGUMENT |  |
| 452 | `text-to-pdf` | pdf | PASS | 114.64 | 1 | OK | OK |  |
| 453 | `thread-splitter` | social | PASS | 51.45 | 0 | OK | INVALID_ARGUMENT |  |
| 454 | `threshold-image` | image | PASS | 47.87 | 1 | OK | INVALID_ARGUMENT |  |
| 455 | `time-add-subtract` | utilities | PASS | 48.52 | 0 | OK | OK |  |
| 456 | `timestamp-converter` | developer | PASS | 45.06 | 0 | OK | INVALID_ARGUMENT |  |
| 457 | `timezone-converter` | utilities | PASS | 46.29 | 0 | OK | INVALID_ARGUMENT |  |
| 458 | `tint-image` | image | PASS | 42.48 | 1 | OK | INVALID_ARGUMENT |  |
| 459 | `tip-calculator` | utilities | PASS | 43.62 | 0 | OK | OK |  |
| 460 | `to-camel-case` | developer | PASS | 44.13 | 0 | OK | INVALID_ARGUMENT |  |
| 461 | `to-constant-case` | developer | PASS | 45.72 | 0 | OK | INVALID_ARGUMENT |  |
| 462 | `to-dot-case` | developer | PASS | 42.39 | 0 | OK | INVALID_ARGUMENT |  |
| 463 | `to-kebab-case` | developer | PASS | 40.77 | 0 | OK | INVALID_ARGUMENT |  |
| 464 | `to-lowercase` | developer | PASS | 38.59 | 0 | OK | INVALID_ARGUMENT |  |
| 465 | `to-pascal-case` | developer | PASS | 41.04 | 0 | OK | INVALID_ARGUMENT |  |
| 466 | `to-path-case` | developer | PASS | 42.25 | 0 | OK | INVALID_ARGUMENT |  |
| 467 | `to-sentence-case` | developer | PASS | 40.48 | 0 | OK | INVALID_ARGUMENT |  |
| 468 | `to-snake-case` | developer | PASS | 40.71 | 0 | OK | INVALID_ARGUMENT |  |
| 469 | `to-title-case` | developer | PASS | 39.37 | 0 | OK | INVALID_ARGUMENT |  |
| 470 | `to-uppercase` | developer | PASS | 40.44 | 0 | OK | INVALID_ARGUMENT |  |
| 471 | `tone-generator` | utilities | PASS | 38.72 | 1 | OK | OK |  |
| 472 | `totp-generator` | developer | PASS | 41.26 | 0 | OK | INVALID_ARGUMENT |  |
| 473 | `transform-image` | image | PASS | 43.7 | 1 | OK | INVALID_ARGUMENT |  |
| 474 | `trim-whitespace` | text | PASS | 42.83 | 0 | OK | INVALID_ARGUMENT |  |
| 475 | `tsv-to-csv` | data | PASS | 43.8 | 0 | OK | INVALID_ARGUMENT |  |
| 476 | `type-scale-calculator` | design | PASS | 38.21 | 0 | OK | OK |  |
| 477 | `unescape-json-string` | data | PASS | 38.85 | 0 | OK | OK |  |
| 478 | `unflatten-json` | data | PASS | 43.53 | 0 | OK | INVALID_ARGUMENT |  |
| 479 | `unicode-codepoint-converter` | developer | PASS | 47.11 | 0 | OK | INVALID_ARGUMENT |  |
| 480 | `unicode-escape` | developer | PASS | 45.74 | 0 | OK | INVALID_ARGUMENT |  |
| 481 | `unicode-inspector` | developer | PASS | 45.06 | 0 | OK | INVALID_ARGUMENT |  |
| 482 | `unit-converter` | utilities | PASS | 46.52 | 0 | OK | OK |  |
| 483 | `unlock-pdf` | pdf | PASS | 63.04 | 1 | OK | INVALID_ARGUMENT |  |
| 484 | `upc-barcode-generator` | utilities | PASS | 68.53 | 2 | OK | INVALID_ARGUMENT |  |
| 485 | `upside-down-text` | text | PASS | 54.89 | 0 | OK | INVALID_ARGUMENT |  |
| 486 | `url-decode` | developer | PASS | 53.88 | 0 | OK | INVALID_ARGUMENT |  |
| 487 | `url-encode` | developer | PASS | 61.52 | 0 | OK | INVALID_ARGUMENT |  |
| 488 | `url-parser` | developer | PASS | 47.47 | 0 | OK | INVALID_ARGUMENT |  |
| 489 | `url-slug-generator` | developer | PASS | 47.96 | 0 | OK | INVALID_ARGUMENT |  |
| 490 | `user-agent-parser` | developer | PASS | 50.77 | 0 | OK | OK |  |
| 491 | `utm-link-builder` | developer | PASS | 43.1 | 0 | OK | INVALID_ARGUMENT |  |
| 492 | `uuid-generator` | developer | PASS | 39.65 | 0 | OK | OK |  |
| 493 | `validate-csv` | data | PASS | 43.05 | 0 | OK | INVALID_ARGUMENT |  |
| 494 | `validate-json` | data | PASS | 40.51 | 0 | OK | INVALID_ARGUMENT |  |
| 495 | `validate-xml` | developer | PASS | 41.7 | 0 | OK | INVALID_ARGUMENT |  |
| 496 | `vat-calculator` | utilities | PASS | 38.85 | 0 | OK | OK |  |
| 497 | `vcard-qr-generator` | utilities | PASS | 116.34 | 3 | OK | OK |  |
| 498 | `video-thumbnail` | media | PASS | 44.45 | 1 | OK | UNSUPPORTED_CODEC |  |
| 499 | `vietqr` | business | PASS | 107.75 | 2 | OK | INVALID_ARGUMENT |  |
| 500 | `vignette-image` | image | PASS | 39.25 | 1 | OK | INVALID_ARGUMENT |  |
| 501 | `voice-recorder` | media | PASS | 43.69 | 1 | OK | UNSUPPORTED_FORMAT |  |
| 502 | `volume-converter` | utilities | PASS | 38.96 | 0 | OK | OK |  |
| 503 | `watermark-image` | image | PASS | 99.27 | 1 | OK | INVALID_ARGUMENT |  |
| 504 | `watermark-pdf` | pdf | PASS | 103.47 | 1 | OK | INVALID_ARGUMENT |  |
| 505 | `web-playground` | developer | PASS | 40.33 | 1 | OK | INVALID_ARGUMENT |  |
| 506 | `webcam-capture` | image | PASS | 39.09 | 1 | OK | UNSUPPORTED_FORMAT |  |
| 507 | `webcam-recorder` | media | PASS | 43.1 | 1 | OK | UNSUPPORTED_FORMAT |  |
| 508 | `webp-to-jpg` | image | PASS | 43.46 | 1 | OK | INVALID_ARGUMENT |  |
| 509 | `webp-to-png` | image | PASS | 42.87 | 1 | OK | INVALID_ARGUMENT |  |
| 510 | `week-number-calculator` | utilities | PASS | 41.18 | 0 | OK | INVALID_ARGUMENT |  |
| 511 | `weighted-average-calculator` | utilities | PASS | 46.05 | 0 | OK | INVALID_ARGUMENT |  |
| 512 | `wifi-qr-generator` | utilities | PASS | 120.15 | 2 | OK | OK |  |
| 513 | `windows-window-frame` | image | PASS | 125.87 | 1 | OK | INVALID_ARGUMENT |  |
| 514 | `word-counter` | text | PASS | 46.42 | 0 | OK | INVALID_ARGUMENT |  |
| 515 | `word-to-pdf` | pdf | PASS | 125.19 | 1 | OK | INVALID_ARGUMENT |  |
| 516 | `workday-counter` | utilities | PASS | 47.92 | 0 | OK | INVALID_ARGUMENT |  |
| 517 | `world-clock` | utilities | PASS | 56.68 | 0 | OK | OK |  |
| 518 | `x-banner-image` | social | PASS | 472.82 | 1 | OK | OK |  |
| 519 | `x-post-image` | social | PASS | 539.13 | 1 | OK | OK |  |
| 520 | `yaml-json-converter` | data | PASS | 44.86 | 0 | OK | INVALID_ARGUMENT |  |
| 521 | `youtube-channel-banner` | social | PASS | 918.42 | 1 | OK | OK |  |
| 522 | `youtube-thumbnail` | social | PASS | 425.74 | 1 | OK | OK |  |
