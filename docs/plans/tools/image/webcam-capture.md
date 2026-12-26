# Webcam Capture (`webcam-capture`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Image](../../categories/image.md) (`image`)
- **GAP field:** `webcam_capture`
- **Description:** Webcam Capture (Image) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run webcam-capture`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe webcam-capture
omni-utility run webcam-capture --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `webcam-capture`.
2. Run `omni-utility run webcam-capture --input '{...}'` or call the `webcam_capture` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Webcam Capture send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run webcam-capture --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
