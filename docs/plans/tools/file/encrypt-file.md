# Encrypt File (`encrypt-file`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [File & Archive](../../categories/file.md) (`file`)
- **GAP field:** `encrypt_file`
- **Description:** Encrypt File (File) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run encrypt-file`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe encrypt-file
omni-utility run encrypt-file --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `encrypt-file`.
2. Run `omni-utility run encrypt-file --input '{...}'` or call the `encrypt_file` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Encrypt File send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run encrypt-file --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
