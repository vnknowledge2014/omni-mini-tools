# Deduplicate CSV Rows (`deduplicate-csv-rows`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Data](../../categories/data.md) (`data`)
- **GAP field:** `deduplicate_csv_rows`
- **Description:** Deduplicate CSV Rows (Data) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run deduplicate-csv-rows`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe deduplicate-csv-rows
omni-utility run deduplicate-csv-rows --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `deduplicate-csv-rows`.
2. Run `omni-utility run deduplicate-csv-rows --input '{...}'` or call the `deduplicate_csv_rows` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Deduplicate CSV Rows send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run deduplicate-csv-rows --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
