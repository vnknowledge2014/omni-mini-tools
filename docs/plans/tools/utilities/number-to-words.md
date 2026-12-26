# Number to Words (`number-to-words`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Utilities](../../categories/utilities.md) (`utilities`)
- **GAP field:** `number_to_words`
- **Description:** Number to Words (Utilities) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run number-to-words`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe number-to-words
omni-utility run number-to-words --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `number-to-words`.
2. Run `omni-utility run number-to-words --input '{...}'` or call the `number_to_words` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Number to Words send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run number-to-words --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
