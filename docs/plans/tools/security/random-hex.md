# Random Hex (`random-hex`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Security](../../categories/security.md) (`security`)
- **GAP field:** `random_hex`
- **Description:** Random Hex (Security) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run random-hex`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe random-hex
omni-utility run random-hex --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `random-hex`.
2. Run `omni-utility run random-hex --input '{...}'` or call the `random_hex` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Random Hex send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run random-hex --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
