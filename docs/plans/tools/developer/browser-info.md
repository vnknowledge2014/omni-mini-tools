# Browser Info (`browser-info`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Developer](../../categories/developer.md) (`developer`)
- **GAP field:** `browser_info`
- **Description:** Browser Info (Developer) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run browser-info`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe browser-info
omni-utility run browser-info --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `browser-info`.
2. Run `omni-utility run browser-info --input '{...}'` or call the `browser_info` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Browser Info send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run browser-info --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
