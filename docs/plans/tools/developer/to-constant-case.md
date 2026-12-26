# Convert to CONSTANT_CASE (`to-constant-case`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Developer](../../categories/developer.md) (`developer`)
- **GAP field:** `to_constant_case`
- **Description:** Convert to CONSTANT_CASE (Developer) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run to-constant-case`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe to-constant-case
omni-utility run to-constant-case --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `to-constant-case`.
2. Run `omni-utility run to-constant-case --input '{...}'` or call the `to_constant_case` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Convert to CONSTANT_CASE send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run to-constant-case --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
