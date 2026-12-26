# PDF N-up Layout (`pdf-nup-layout`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [PDF](../../categories/pdf.md) (`pdf`)
- **GAP field:** `pdf_nup_layout`
- **Description:** PDF N-up Layout (PDF) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run pdf-nup-layout`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe pdf-nup-layout
omni-utility run pdf-nup-layout --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `pdf-nup-layout`.
2. Run `omni-utility run pdf-nup-layout --input '{...}'` or call the `pdf_nup_layout` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does PDF N-up Layout send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run pdf-nup-layout --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
