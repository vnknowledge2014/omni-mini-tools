# Spacing Scale Calculator (`spacing-scale-calculator`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Design](../../categories/design.md) (`design`)
- **GAP field:** `spacing_scale_calculator`
- **Description:** Spacing Scale Calculator (Design) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run spacing-scale-calculator`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe spacing-scale-calculator
omni-utility run spacing-scale-calculator --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `spacing-scale-calculator`.
2. Run `omni-utility run spacing-scale-calculator --input '{...}'` or call the `spacing_scale_calculator` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Spacing Scale Calculator send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run spacing-scale-calculator --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
