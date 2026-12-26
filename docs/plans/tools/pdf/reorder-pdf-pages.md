# Reorder PDF Pages (`reorder-pdf-pages`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [PDF](../../categories/pdf.md) (`pdf`)
- **GAP field:** `reorder_pdf_pages`
- **Description:** Reorder PDF Pages (PDF) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run reorder-pdf-pages`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe reorder-pdf-pages
omni-utility run reorder-pdf-pages --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `reorder-pdf-pages`.
2. Run `omni-utility run reorder-pdf-pages --input '{...}'` or call the `reorder_pdf_pages` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Reorder PDF Pages send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run reorder-pdf-pages --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
