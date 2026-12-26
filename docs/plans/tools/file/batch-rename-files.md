# Batch Rename Files (`batch-rename-files`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [File & Archive](../../categories/file.md) (`file`)
- **GAP field:** `batch_rename_files`
- **Description:** Batch Rename Files (File) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run batch-rename-files`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe batch-rename-files
omni-utility run batch-rename-files --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `batch-rename-files`.
2. Run `omni-utility run batch-rename-files --input '{...}'` or call the `batch_rename_files` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Batch Rename Files send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run batch-rename-files --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
