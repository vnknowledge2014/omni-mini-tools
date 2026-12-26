# Chroma Key (Green Screen) Remover (`chroma-key-image`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Image](../../categories/image.md) (`image`)
- **GAP field:** `chroma_key_image`
- **Description:** Chroma Key (Green Screen) Remover (Image) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run chroma-key-image`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe chroma-key-image
omni-utility run chroma-key-image --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `chroma-key-image`.
2. Run `omni-utility run chroma-key-image --input '{...}'` or call the `chroma_key_image` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Chroma Key (Green Screen) Remover send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run chroma-key-image --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
