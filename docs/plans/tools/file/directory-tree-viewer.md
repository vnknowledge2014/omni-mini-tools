# Directory Tree Viewer (`directory-tree-viewer`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [File & Archive](../../categories/file.md) (`file`)
- **GAP field:** `directory_tree_viewer`
- **Description:** Directory Tree Viewer (File) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run directory-tree-viewer`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe directory-tree-viewer
omni-utility run directory-tree-viewer --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `directory-tree-viewer`.
2. Run `omni-utility run directory-tree-viewer --input '{...}'` or call the `directory_tree_viewer` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Directory Tree Viewer send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run directory-tree-viewer --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
