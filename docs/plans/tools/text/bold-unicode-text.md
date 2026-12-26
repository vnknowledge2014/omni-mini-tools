# Bold Unicode Text (`bold-unicode-text`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Text](../../categories/text.md) (`text`)
- **GAP field:** `bold_unicode_text`
- **Description:** Bold Unicode Text (Text) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run bold-unicode-text`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe bold-unicode-text
omni-utility run bold-unicode-text --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `bold-unicode-text`.
2. Run `omni-utility run bold-unicode-text --input '{...}'` or call the `bold_unicode_text` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Bold Unicode Text send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run bold-unicode-text --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
