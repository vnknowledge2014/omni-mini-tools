# Markdown Preview (`markdown-preview`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Text](../../categories/text.md) (`text`)
- **GAP field:** `markdown_preview`
- **Description:** Markdown Preview (Text) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run markdown-preview`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe markdown-preview
omni-utility run markdown-preview --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `markdown-preview`.
2. Run `omni-utility run markdown-preview --input '{...}'` or call the `markdown_preview` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Markdown Preview send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run markdown-preview --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
