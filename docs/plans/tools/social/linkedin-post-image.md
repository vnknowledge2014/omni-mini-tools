# LinkedIn Post Image (`linkedin-post-image`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Social](../../categories/social.md) (`social`)
- **GAP field:** `linkedin_post_image`
- **Description:** LinkedIn Post Image (Social) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run linkedin-post-image`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe linkedin-post-image
omni-utility run linkedin-post-image --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `linkedin-post-image`.
2. Run `omni-utility run linkedin-post-image --input '{...}'` or call the `linkedin_post_image` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does LinkedIn Post Image send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run linkedin-post-image --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
