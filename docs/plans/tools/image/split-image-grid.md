# Split Image Grid (`split-image-grid`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Image](../../categories/image.md) (`image`)
- **GAP field:** `split_image_grid`
- **Description:** Split Image Grid (Image) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run split-image-grid`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe split-image-grid
omni-utility run split-image-grid --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `split-image-grid`.
2. Run `omni-utility run split-image-grid --input '{...}'` or call the `split_image_grid` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Split Image Grid send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run split-image-grid --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
