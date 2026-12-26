# Audio Waveform Image (`audio-waveform-image`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Media](../../categories/media.md) (`media`)
- **GAP field:** `audio_waveform_image`
- **Description:** Audio Waveform Image (Media) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run audio-waveform-image`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe audio-waveform-image
omni-utility run audio-waveform-image --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `audio-waveform-image`.
2. Run `omni-utility run audio-waveform-image --input '{...}'` or call the `audio_waveform_image` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Audio Waveform Image send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run audio-waveform-image --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
