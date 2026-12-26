# Color Palette Generator (`color-palette-generator`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Design](../../categories/design.md) (`design`)
- **GAP field:** `color_palette_generator`
- **Description:** Color Palette Generator (Design) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run color-palette-generator`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe color-palette-generator
omni-utility run color-palette-generator --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `color-palette-generator`.
2. Run `omni-utility run color-palette-generator --input '{...}'` or call the `color_palette_generator` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Color Palette Generator send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run color-palette-generator --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
