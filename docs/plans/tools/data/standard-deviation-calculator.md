# Standard Deviation Calculator (`standard-deviation-calculator`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Data](../../categories/data.md) (`data`)
- **GAP field:** `standard_deviation_calculator`
- **Description:** Standard Deviation Calculator (Data) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run standard-deviation-calculator`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe standard-deviation-calculator
omni-utility run standard-deviation-calculator --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `standard-deviation-calculator`.
2. Run `omni-utility run standard-deviation-calculator --input '{...}'` or call the `standard_deviation_calculator` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Standard Deviation Calculator send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run standard-deviation-calculator --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
