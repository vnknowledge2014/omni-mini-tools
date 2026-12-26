# DTMF Tone Generator (`dtmf-tone-generator`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Media](../../categories/media.md) (`media`)
- **GAP field:** `dtmf_tone_generator`
- **Description:** DTMF Tone Generator (Media) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run dtmf-tone-generator`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe dtmf-tone-generator
omni-utility run dtmf-tone-generator --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `dtmf-tone-generator`.
2. Run `omni-utility run dtmf-tone-generator --input '{...}'` or call the `dtmf_tone_generator` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does DTMF Tone Generator send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run dtmf-tone-generator --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
