# Time Add / Subtract (`time-add-subtract`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Utilities](../../categories/utilities.md) (`utilities`)
- **GAP field:** `time_add_subtract`
- **Description:** Time Add / Subtract (Utilities) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run time-add-subtract`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe time-add-subtract
omni-utility run time-add-subtract --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `time-add-subtract`.
2. Run `omni-utility run time-add-subtract --input '{...}'` or call the `time_add_subtract` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Time Add / Subtract send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run time-add-subtract --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
