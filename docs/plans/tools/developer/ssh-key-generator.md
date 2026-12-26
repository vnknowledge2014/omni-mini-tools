# SSH Key Generator (`ssh-key-generator`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Developer](../../categories/developer.md) (`developer`)
- **GAP field:** `ssh_key_generator`
- **Description:** SSH Key Generator (Developer) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run ssh-key-generator`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe ssh-key-generator
omni-utility run ssh-key-generator --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `ssh-key-generator`.
2. Run `omni-utility run ssh-key-generator --input '{...}'` or call the `ssh_key_generator` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does SSH Key Generator send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run ssh-key-generator --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
