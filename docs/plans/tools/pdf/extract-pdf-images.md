# Extract PDF Images (`extract-pdf-images`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [PDF](../../categories/pdf.md) (`pdf`)
- **GAP field:** `extract_pdf_images`
- **Description:** Extract PDF Images (PDF) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run extract-pdf-images`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe extract-pdf-images
omni-utility run extract-pdf-images --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `extract-pdf-images`.
2. Run `omni-utility run extract-pdf-images --input '{...}'` or call the `extract_pdf_images` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Extract PDF Images send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run extract-pdf-images --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
