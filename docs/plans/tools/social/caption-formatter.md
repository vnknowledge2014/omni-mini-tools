# Caption Formatter (`caption-formatter`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Social](../../categories/social.md) (`social`)
- **GAP field:** `caption_formatter`
- **Description:** Caption Formatter (Social) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run caption-formatter`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe caption-formatter
omni-utility run caption-formatter --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `caption-formatter`.
2. Run `omni-utility run caption-formatter --input '{...}'` or call the `caption_formatter` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Caption Formatter send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run caption-formatter --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
