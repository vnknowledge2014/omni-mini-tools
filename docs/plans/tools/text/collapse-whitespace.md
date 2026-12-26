# Collapse Whitespace (`collapse-whitespace`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Text](../../categories/text.md) (`text`)
- **GAP field:** `collapse_whitespace`
- **Description:** Collapse Whitespace (Text) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run collapse-whitespace`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe collapse-whitespace
omni-utility run collapse-whitespace --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `collapse-whitespace`.
2. Run `omni-utility run collapse-whitespace --input '{...}'` or call the `collapse_whitespace` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Collapse Whitespace send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run collapse-whitespace --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
