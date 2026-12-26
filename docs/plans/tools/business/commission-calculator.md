# Commission Calculator (`commission-calculator`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Business](../../categories/business.md) (`business`)
- **GAP field:** `commission_calculator`
- **Description:** Commission Calculator (Business) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run commission-calculator`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe commission-calculator
omni-utility run commission-calculator --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `commission-calculator`.
2. Run `omni-utility run commission-calculator --input '{...}'` or call the `commission_calculator` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Commission Calculator send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run commission-calculator --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
