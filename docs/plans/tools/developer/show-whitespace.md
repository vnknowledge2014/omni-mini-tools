# Show Whitespace (`show-whitespace`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Developer](../../categories/developer.md) (`developer`)
- **GAP field:** `show_whitespace`
- **Description:** Show Whitespace (Developer) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run show-whitespace`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe show-whitespace
omni-utility run show-whitespace --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `show-whitespace`.
2. Run `omni-utility run show-whitespace --input '{...}'` or call the `show_whitespace` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Show Whitespace send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run show-whitespace --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
