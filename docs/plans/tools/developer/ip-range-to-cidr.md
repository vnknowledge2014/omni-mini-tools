# IP Range to CIDR Converter (`ip-range-to-cidr`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Developer](../../categories/developer.md) (`developer`)
- **GAP field:** `ip_range_to_cidr`
- **Description:** IP Range to CIDR Converter (Developer) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run ip-range-to-cidr`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe ip-range-to-cidr
omni-utility run ip-range-to-cidr --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `ip-range-to-cidr`.
2. Run `omni-utility run ip-range-to-cidr --input '{...}'` or call the `ip_range_to_cidr` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does IP Range to CIDR Converter send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run ip-range-to-cidr --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
