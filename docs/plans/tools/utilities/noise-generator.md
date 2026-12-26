# White, Pink & Brown Noise Generator (`noise-generator`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Utilities](../../categories/utilities.md) (`utilities`)
- **GAP field:** `noise_generator`
- **Description:** White, Pink & Brown Noise Generator (Utilities) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run noise-generator`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe noise-generator
omni-utility run noise-generator --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `noise-generator`.
2. Run `omni-utility run noise-generator --input '{...}'` or call the `noise_generator` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does White, Pink & Brown Noise Generator send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run noise-generator --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
