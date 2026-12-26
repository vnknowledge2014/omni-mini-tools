# Extract Video Frames (`extract-video-frames`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Media](../../categories/media.md) (`media`)
- **GAP field:** `extract_video_frames`
- **Description:** Extract Video Frames (Media) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run extract-video-frames`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe extract-video-frames
omni-utility run extract-video-frames --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `extract-video-frames`.
2. Run `omni-utility run extract-video-frames --input '{...}'` or call the `extract_video_frames` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Extract Video Frames send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run extract-video-frames --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
