# PDF Header & Footer (`pdf-header-footer`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [PDF](../../categories/pdf.md) (`pdf`)
- **GAP field:** `pdf_header_footer`
- **Description:** PDF Header & Footer (PDF) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run pdf-header-footer`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe pdf-header-footer
omni-utility run pdf-header-footer --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `pdf-header-footer`.
2. Run `omni-utility run pdf-header-footer --input '{...}'` or call the `pdf_header_footer` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does PDF Header & Footer send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run pdf-header-footer --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
