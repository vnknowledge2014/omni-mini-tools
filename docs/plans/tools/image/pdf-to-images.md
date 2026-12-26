# PDF to Images (`pdf-to-images`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Image](../../categories/image.md) (`image`)
- **GAP field:** `pdf_to_images`
- **Description:** PDF to Images (Image) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run pdf-to-images`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe pdf-to-images
omni-utility run pdf-to-images --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `pdf-to-images`.
2. Run `omni-utility run pdf-to-images --input '{...}'` or call the `pdf_to_images` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does PDF to Images send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run pdf-to-images --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
