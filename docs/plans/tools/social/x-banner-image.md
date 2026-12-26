# X (Twitter) Banner Image (`x-banner-image`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Social](../../categories/social.md) (`social`)
- **GAP field:** `x_banner_image`
- **Description:** X (Twitter) Banner Image (Social) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run x-banner-image`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe x-banner-image
omni-utility run x-banner-image --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `x-banner-image`.
2. Run `omni-utility run x-banner-image --input '{...}'` or call the `x_banner_image` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does X (Twitter) Banner Image send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run x-banner-image --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
