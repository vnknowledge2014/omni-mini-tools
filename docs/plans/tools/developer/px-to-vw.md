# px to vw/vh Converter (`px-to-vw`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Developer](../../categories/developer.md) (`developer`)
- **GAP field:** `px_to_vw`
- **Description:** px to vw/vh Converter (Developer) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run px-to-vw`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe px-to-vw
omni-utility run px-to-vw --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `px-to-vw`.
2. Run `omni-utility run px-to-vw --input '{...}'` or call the `px_to_vw` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does px to vw/vh Converter send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run px-to-vw --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
