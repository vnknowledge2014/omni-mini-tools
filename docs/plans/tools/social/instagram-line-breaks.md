# Instagram Line Breaks (`instagram-line-breaks`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Social](../../categories/social.md) (`social`)
- **GAP field:** `instagram_line_breaks`
- **Description:** Instagram Line Breaks (Social) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run instagram-line-breaks`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe instagram-line-breaks
omni-utility run instagram-line-breaks --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `instagram-line-breaks`.
2. Run `omni-utility run instagram-line-breaks --input '{...}'` or call the `instagram_line_breaks` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Instagram Line Breaks send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run instagram-line-breaks --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
