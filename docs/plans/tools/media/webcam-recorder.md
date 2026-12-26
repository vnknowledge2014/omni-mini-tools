# Webcam Recorder (`webcam-recorder`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Media](../../categories/media.md) (`media`)
- **GAP field:** `webcam_recorder`
- **Description:** Webcam Recorder (Media) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run webcam-recorder`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe webcam-recorder
omni-utility run webcam-recorder --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `webcam-recorder`.
2. Run `omni-utility run webcam-recorder --input '{...}'` or call the `webcam_recorder` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Webcam Recorder send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run webcam-recorder --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
