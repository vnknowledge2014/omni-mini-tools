# Shuffle Lines (`shuffle-lines`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Text](../../categories/text.md) (`text`)
- **GAP field:** `shuffle_lines`
- **Description:** Shuffle Lines (Text) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run shuffle-lines`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe shuffle-lines
omni-utility run shuffle-lines --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `shuffle-lines`.
2. Run `omni-utility run shuffle-lines --input '{...}'` or call the `shuffle_lines` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Shuffle Lines send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run shuffle-lines --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
