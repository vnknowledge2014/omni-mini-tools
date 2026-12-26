# Create ZIP (`create-zip`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [File & Archive](../../categories/file.md) (`file`)
- **GAP field:** `create_zip`
- **Description:** Create ZIP (File) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run create-zip`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe create-zip
omni-utility run create-zip --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `create-zip`.
2. Run `omni-utility run create-zip --input '{...}'` or call the `create_zip` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Create ZIP send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run create-zip --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
