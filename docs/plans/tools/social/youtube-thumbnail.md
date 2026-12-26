# YouTube Thumbnail (`youtube-thumbnail`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Social](../../categories/social.md) (`social`)
- **GAP field:** `youtube_thumbnail`
- **Description:** YouTube Thumbnail (Social) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run youtube-thumbnail`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe youtube-thumbnail
omni-utility run youtube-thumbnail --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `youtube-thumbnail`.
2. Run `omni-utility run youtube-thumbnail --input '{...}'` or call the `youtube_thumbnail` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does YouTube Thumbnail send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run youtube-thumbnail --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
