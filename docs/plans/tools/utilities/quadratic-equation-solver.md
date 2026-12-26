# Quadratic Equation Solver (`quadratic-equation-solver`)

> Omni Utility — A product designed by Infinite Agent Labs.

- **Primary category:** [Utilities](../../categories/utilities.md) (`utilities`)
- **GAP field:** `quadratic_equation_solver`
- **Description:** Quadratic Equation Solver (Utilities) tool in Omni Utility by Infinite Agent Labs. Runs offline in native Rust via CLI (`omni-utility run quadratic-equation-solver`) or the GAP gateway (`omni-utility-server`), prioritizing speed, determinism, and local privacy.

## Usage

```bash
omni-utility describe quadratic-equation-solver
omni-utility run quadratic-equation-solver --input '{}' --out ./out
```

## Workflow

1. Prepare JSON input (or read from a file with `--in`) for `quadratic-equation-solver`.
2. Run `omni-utility run quadratic-equation-solver --input '{...}'` or call the `quadratic_equation_solver` field via `omni-utility-server`.
3. Read the JSON result from stdout and write any artifacts safely with `--out <DIR>`.

## FAQ

- **Does Quadratic Equation Solver send data to external servers?** No. Omni Utility (Infinite Agent Labs) processes everything locally in native Rust; local filesystem access is only enabled in the local CLI and disabled by default on the gateway.
- **How can I automate this tool in scripts or AI agents?** Invoke `omni-utility run quadratic-equation-solver --stdin`, `omni-utility batch`, or query it through GAP GraphQL/MCP/A2A via `omni-utility-server`.
