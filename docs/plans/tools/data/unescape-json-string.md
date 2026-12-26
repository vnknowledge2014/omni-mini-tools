# Unescape JSON String (`unescape-json-string`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Data](../../categories/data.md) (`data`)
- **GAP field:** `unescape_json_string`
- **Description:** Unescape JSON String (Data) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run unescape-json-string`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe unescape-json-string
omni-utility run unescape-json-string --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `unescape-json-string`.
2. Run `omni-utility run unescape-json-string --input '{...}'` or call the `unescape_json_string` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Unescape JSON String send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run unescape-json-string --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
