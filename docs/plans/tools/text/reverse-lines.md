# Reverse Lines (`reverse-lines`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Text](../../categories/text.md) (`text`)
- **GAP field:** `reverse_lines`
- **Description:** Reverse Lines (Text) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run reverse-lines`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe reverse-lines
omni-utility run reverse-lines --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `reverse-lines`.
2. Run `omni-utility run reverse-lines --input '{...}'` or call the `reverse_lines` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Reverse Lines send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run reverse-lines --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
