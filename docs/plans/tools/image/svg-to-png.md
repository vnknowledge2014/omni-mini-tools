# SVG to PNG (`svg-to-png`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Image](../../categories/image.md) (`image`)
- **GAP field:** `svg_to_png`
- **Description:** SVG to PNG (Image) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run svg-to-png`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe svg-to-png
omni-utility run svg-to-png --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `svg-to-png`.
2. Run `omni-utility run svg-to-png --input '{...}'` or call the `svg_to_png` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does SVG to PNG send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run svg-to-png --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
