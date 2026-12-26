# Restrict PDF Permissions (`restrict-pdf-permissions`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [PDF](../../categories/pdf.md) (`pdf`)
- **GAP field:** `restrict_pdf_permissions`
- **Description:** Restrict PDF Permissions (PDF) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run restrict-pdf-permissions`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe restrict-pdf-permissions
omni-utility run restrict-pdf-permissions --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `restrict-pdf-permissions`.
2. Run `omni-utility run restrict-pdf-permissions --input '{...}'` or call the `restrict_pdf_permissions` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Restrict PDF Permissions send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run restrict-pdf-permissions --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
