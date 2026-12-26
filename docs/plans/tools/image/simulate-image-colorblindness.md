# Simulate Image Color Blindness (`simulate-image-colorblindness`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Image](../../categories/image.md) (`image`)
- **GAP field:** `simulate_image_colorblindness`
- **Description:** Simulate Image Color Blindness (Image) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run simulate-image-colorblindness`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe simulate-image-colorblindness
omni-utility run simulate-image-colorblindness --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `simulate-image-colorblindness`.
2. Run `omni-utility run simulate-image-colorblindness --input '{...}'` or call the `simulate_image_colorblindness` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Simulate Image Color Blindness send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run simulate-image-colorblindness --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
