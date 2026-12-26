# Remove PDF Metadata (`remove-pdf-metadata`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [PDF](../../categories/pdf.md) (`pdf`)
- **GAP field:** `remove_pdf_metadata`
- **Description:** Remove PDF Metadata (PDF) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run remove-pdf-metadata`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe remove-pdf-metadata
omni-utility run remove-pdf-metadata --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `remove-pdf-metadata`.
2. Run `omni-utility run remove-pdf-metadata --input '{...}'` or call the `remove_pdf_metadata` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Remove PDF Metadata send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run remove-pdf-metadata --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
