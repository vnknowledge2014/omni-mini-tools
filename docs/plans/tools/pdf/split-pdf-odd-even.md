# Split PDF Odd / Even Pages (`split-pdf-odd-even`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [PDF](../../categories/pdf.md) (`pdf`)
- **GAP field:** `split_pdf_odd_even`
- **Description:** Split PDF Odd / Even Pages (PDF) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run split-pdf-odd-even`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe split-pdf-odd-even
omni-utility run split-pdf-odd-even --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `split-pdf-odd-even`.
2. Run `omni-utility run split-pdf-odd-even --input '{...}'` or call the `split_pdf_odd_even` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Split PDF Odd / Even Pages send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run split-pdf-odd-even --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
