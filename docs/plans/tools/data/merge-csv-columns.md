# Merge CSV Columns (`merge-csv-columns`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Data](../../categories/data.md) (`data`)
- **GAP field:** `merge_csv_columns`
- **Description:** Merge CSV Columns (Data) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run merge-csv-columns`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe merge-csv-columns
omni-utility run merge-csv-columns --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `merge-csv-columns`.
2. Run `omni-utility run merge-csv-columns --input '{...}'` or call the `merge_csv_columns` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Merge CSV Columns send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run merge-csv-columns --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
