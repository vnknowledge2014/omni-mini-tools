# Omni Utility — Copy Deck

## Hero
Omni Utility runs 522 native Rust tools offline on your machine.
Run the CLI, serve the GAP v2.2.0 gateway, or call the local System-1 agent.
Explore 522 tools.
Download v0.1.0.

## Compare
One binary, zero cloud.
Most tool sites upload your files to third-party servers.
Omni Utility compiles 522 tools into a single native Rust binary with local execution and zero monthly hosting fees.

## Architecture
How one request runs.
First, lexical rules check safety and match direct commands in about 1 millisecond.
Next, optional embeddings and Laya System-1 route ambiguous requests in about 12 milliseconds.
Then, the 12-branch GAP v2.2.0 gateway runs deterministic queries under Cedar policies.
Finally, complex tasks escalate to your configured provider across 20 presets.

## Product Gallery & Explorer
Explore all 522 tools.
Open a tool to view its description, input workflow, FAQ, and copyable commands.
Type a tool name or category to filter the registry locally.
Select a category tab to narrow the list.
Press Escape or click outside the dialog to close it.

## Verified Metrics
Verified every build.
522 tools pass the automated selftest suite.
44.1 seconds cover 1,044 tool invocations.
206 workspace tests pass with zero failures.
20 AI provider and gateway presets ship ready to configure.
12 sharded GAP v2.2.0 branches enforce trust tiers.
0 unsafe blocks appear in the four library crates.

## Controls You Own
Keep local files blocked on the gateway until you opt in.
Isolate outbound HTTP calls inside the T1 network branch.
Use environment variable references instead of plaintext API keys.
Switch between System-1 local routing and 20 AI providers.
Keep optional docs, lsp, media, and code-wasm adapters off by default.

## Frequently Asked Questions
Does Omni Utility upload my files?
No. All 522 tools execute locally in native Rust.
The gateway disables local filesystem reads and blocks private network addresses by default.

Should I use the CLI or the GAP server?
Use the `omni-utility` CLI for direct local commands and scripts.
Run `omni-utility-server` when agents connect over GraphQL, MCP, A2A, AG-UI, or local Unix sockets.

How are AI API keys stored?
Config files accept `api_key_env` names only.
Plaintext keys inside `providers.toml` fail validation before the agent sends a request.

Which platforms have release archives?
The release workflow builds archives for Linux x86_64, macOS Apple Silicon, macOS Intel, and Windows x86_64.
Every release publishes a `SHA256SUMS.txt` file for verification.

Are GAP v2.2.0 docs, lsp, and media adapters enabled by default?
No. They stay opt-in behind Cargo features so the default binary stays small and avoids external tool requirements.

What license governs Omni Utility?
Infinite Agent Labs releases Omni Utility under Apache License 2.0.

## Install
Install one binary for your platform and verify its SHA-256 checksum.
Select your operating system, then copy the install command.
