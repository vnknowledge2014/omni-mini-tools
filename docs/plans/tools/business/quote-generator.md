# Quote Generator (`quote-generator`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Business](../../categories/business.md) (`business`)
- **GAP field:** `quote_generator`
- **Description:** Quote Generator (Business) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run quote-generator`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe quote-generator
omni-utility run quote-generator --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `quote-generator`.
2. Run `omni-utility run quote-generator --input '{...}'` or call the `quote_generator` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Quote Generator send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run quote-generator --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
