# Extract Image Palette (`extract-image-palette`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Image](../../categories/image.md) (`image`)
- **GAP field:** `extract_image_palette`
- **Description:** Extract Image Palette (Image) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run extract-image-palette`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe extract-image-palette
omni-utility run extract-image-palette --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `extract-image-palette`.
2. Run `omni-utility run extract-image-palette --input '{...}'` or call the `extract_image_palette` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Extract Image Palette send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run extract-image-palette --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
