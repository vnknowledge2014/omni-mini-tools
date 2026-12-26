# ROT13 / ROT47 Cipher (`rot13-cipher`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Developer](../../categories/developer.md) (`developer`)
- **GAP field:** `rot13_cipher`
- **Description:** ROT13 / ROT47 Cipher (Developer) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run rot13-cipher`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe rot13-cipher
omni-utility run rot13-cipher --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `rot13-cipher`.
2. Run `omni-utility run rot13-cipher --input '{...}'` or call the `rot13_cipher` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does ROT13 / ROT47 Cipher send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run rot13-cipher --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
