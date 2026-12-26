# Reports — Omni Utility (Infinite Agent Labs)

Automated selftest report covering all **522 tools** via `scripts/run_all_tools.py`:

- [`522-tool-selftest.md`](522-tool-selftest.md) — detailed per-tool report.
- [`522-tool-selftest.json`](522-tool-selftest.json) — machine-readable JSON output.
- [`522-tool-selftest.csv`](522-tool-selftest.csv) — summary CSV table.

Method:

1. Each tool runs twice: synthesized sample input and empty input `{}`.
2. Runtime-generated fixtures: PNG, minimal PDF, WAV, GIF, ZIP, QR, AVIF, MP4 (when `ffmpeg` is available), `OMNIUENC` v1 container, DOCX/PPTX, and OFL font.
3. Executed through `target/release/omni-utility run --in ... --out ...` (falling back to `target/debug/omni-utility`).
4. Classification: `PASS` / `NEEDS_INPUT` / `UNSUPPORTED` / `FAIL` / `TIMEOUT` (`http-request` passes only when blocking the loopback SSRF probe with `NETWORK_DENIED`).
