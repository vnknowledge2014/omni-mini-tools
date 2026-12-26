# Snapshot PDF Page (`snapshot-pdf-page`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [PDF](../../categories/pdf.md) (`pdf`)
- **GAP field:** `snapshot_pdf_page`
- **Description:** Snapshot PDF Page (PDF) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run snapshot-pdf-page`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe snapshot-pdf-page
omni-utility run snapshot-pdf-page --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `snapshot-pdf-page`.
2. Run `omni-utility run snapshot-pdf-page --input '{...}'` or call the `snapshot_pdf_page` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Snapshot PDF Page send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run snapshot-pdf-page --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
