# Remove Image Background (`remove-image-background`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Image](../../categories/image.md) (`image`)
- **GAP field:** `remove_image_background`
- **Description:** Remove Image Background (Image) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run remove-image-background`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe remove-image-background
omni-utility run remove-image-background --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `remove-image-background`.
2. Run `omni-utility run remove-image-background --input '{...}'` or call the `remove_image_background` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Remove Image Background send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run remove-image-background --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
