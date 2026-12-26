# JWT Security Checker (`jwt-security-checker`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Security](../../categories/security.md) (`security`)
- **GAP field:** `jwt_security_checker`
- **Description:** JWT Security Checker (Security) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run jwt-security-checker`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe jwt-security-checker
omni-utility run jwt-security-checker --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `jwt-security-checker`.
2. Run `omni-utility run jwt-security-checker --input '{...}'` or call the `jwt_security_checker` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does JWT Security Checker send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run jwt-security-checker --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
