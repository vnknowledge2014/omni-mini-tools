# Color Contrast Checker (`color-contrast-checker`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Design](../../categories/design.md) (`design`)
- **GAP field:** `color_contrast_checker`
- **Description:** Color Contrast Checker (Design) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run color-contrast-checker`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe color-contrast-checker
omni-utility run color-contrast-checker --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `color-contrast-checker`.
2. Run `omni-utility run color-contrast-checker --input '{...}'` or call the `color_contrast_checker` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Color Contrast Checker send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run color-contrast-checker --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
