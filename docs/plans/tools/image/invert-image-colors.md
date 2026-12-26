# Invert Image Colors (`invert-image-colors`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Image](../../categories/image.md) (`image`)
- **GAP field:** `invert_image_colors`
- **Description:** Invert Image Colors (Image) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run invert-image-colors`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe invert-image-colors
omni-utility run invert-image-colors --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `invert-image-colors`.
2. Run `omni-utility run invert-image-colors --input '{...}'` or call the `invert_image_colors` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Invert Image Colors send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run invert-image-colors --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
