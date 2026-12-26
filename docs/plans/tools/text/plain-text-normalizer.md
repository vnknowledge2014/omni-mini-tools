# Plain Text Normalizer (`plain-text-normalizer`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Text](../../categories/text.md) (`text`)
- **GAP field:** `plain_text_normalizer`
- **Description:** Plain Text Normalizer (Text) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run plain-text-normalizer`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe plain-text-normalizer
omni-utility run plain-text-normalizer --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `plain-text-normalizer`.
2. Run `omni-utility run plain-text-normalizer --input '{...}'` or call the `plain_text_normalizer` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Plain Text Normalizer send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run plain-text-normalizer --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
