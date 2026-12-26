# Sort JSON Keys (`sort-json-keys`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Data](../../categories/data.md) (`data`)
- **GAP field:** `sort_json_keys`
- **Description:** Sort JSON Keys (Data) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run sort-json-keys`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe sort-json-keys
omni-utility run sort-json-keys --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `sort-json-keys`.
2. Run `omni-utility run sort-json-keys --input '{...}'` or call the `sort_json_keys` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Sort JSON Keys send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run sort-json-keys --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
