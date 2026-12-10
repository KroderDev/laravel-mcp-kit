# Laravel MCP Kit

**Own your MCP integration.** `cargo-laravel-mcp` adds editable Rust source for a native Model Context Protocol (MCP) integration to an existing Laravel Rust application. The app depends directly on the [official `rmcp` SDK](https://github.com/modelcontextprotocol/rust-sdk); it builds and runs after the CLI is uninstalled.

This is an early, community-maintained project unaffiliated with Laravel. The crate is not yet published.

## Quick start

Install from this checkout with stable Rust and `rustfmt`. [`rust-toolchain.toml`](rust-toolchain.toml) configures both for rustup users:

```sh
cargo install --path . --locked
```

The intended distribution command after release is `cargo install cargo-laravel-mcp`. In a supported Laravel Rust app, start from a clean working tree and run:

```sh
cargo laravel-mcp init --dry-run      # review the complete diff, including Cargo.lock
cargo laravel-mcp init               # apply and run cargo check --locked --all-targets
cargo laravel-mcp doctor             # check structure, compile, and validate settings without binding
cargo laravel-mcp add tool GetProfile # creates get_profile.rs and registers the tool
cargo test --locked --test mcp_smoke  # official SDK client, real MCP subprocess
```

Implement `get_profile` in `src/mcp/tools/get_profile.rs`; the generator supplies a placeholder. Try the included `greet` tool with `{"name":"Laravel"}` at `http://127.0.0.1:8081/mcp` using a Streamable HTTP client.

### Run MCP independently

The generated code registers `mcp:serve` in the existing Laravel binary. Start each workload as its own process; replace `app` below with your built binary name:

```sh
./app serve
./app mcp:serve
./app queue:work
```

For development, `cargo run -- mcp:serve` works with the supported single-binary scaffold. Each process boots the same application definition and its own Laravel container and Tokio runtime. The MCP listener does not start the Laravel web server or call it over HTTP. Each tool call enters a fresh Laravel context, where Laravel services and database helpers are available. Web middleware and session identity do not carry over: authenticate MCP callers and apply the app's policies explicitly.

## Compatibility

[`compatibility.toml`](compatibility.toml) lists the exact crates.io releases of Laravel Rust and `rmcp` supported by this CLI, and the corresponding [official scaffold](https://github.com/laravel/rust) revision. CI checks the stock scaffold and a SQLite variant on Linux with Rust stable.

Use `laravel new --rust` with the supported scaffold release or check out the recorded revision. The CLI expects the `app` library, `src/main.rs` calling `app::configure().run()`, external `config` and `console` modules, and ordinary crates.io dependencies. Custom bootstraps, multi-package workspaces, patches, path/git dependencies, and preexisting `rmcp` installs are outside automatic initialization. The CLI refuses dependency resolutions that remove or replace existing locked package versions. Resolve any conflict yourself before retrying.

## Runtime configuration

Set these through the Laravel app environment or its `.env`:

| Variable | Default | Notes |
| --- | --- | --- |
| `MCP_BIND` | `127.0.0.1:8081` | Loopback IP and port only. |
| `MCP_MAX_CONCURRENT_REQUESTS` | `32` | Process-local admission limit (1–1024); full listeners return HTTP 503. |
| `MCP_REQUEST_TIMEOUT_MS` | `15000` | HTTP request and tool execution deadlines (1–300000). |
| `MCP_SHUTDOWN_TIMEOUT_MS` | `5000` | Bounded graceful shutdown after Ctrl+C or Unix SIGTERM (1–60000). |

The listener serves stateless Streamable HTTP with JSON responses and no replica affinity. It retains the SDK's host checks and rejects browser Origins by default. **The generated listener has no authentication and is for trusted local use.** Before publishing or proxying it, integrate app-specific authentication, authorization and TLS; a loopback upstream behind a public proxy is still public. See [SECURITY.md](SECURITY.md).

The default integration does not support resumable sessions or cross-replica cancellation. Request and shutdown limits are cooperative: design tools so dropping their futures is safe, and manage detached work explicitly. Size downstream connection pools and rate limits across all replicas.

## Source ownership and recovery

Review and commit the generated files, `.laravel-mcp.toml`, manifest edits and lockfile in your app. Re-running `init` retains local edits; structural changes it cannot reconcile are reported for manual review. `add tool` adds a file and edits only the native `ToolRouter` composition. The CLI uses `rustfmt` on new Rust files and leaves unrelated source formatting alone.

If compilation fails, the CLI attempts to restore its planned edits. If interrupted or rollback cannot finish safely, review `.laravel-mcp-recovery/RECOVER.txt` and its `before/` backups, compare against your working tree, and remove the recovery directory after reconciliation. Cargo artifacts or effects of application build scripts are not rolled back. Run the CLI only on apps you trust; compile verification executes Cargo build scripts and `doctor` boots application providers.

## Repository guide

- [`src/`](src/) — Cargo discovery, compatibility, manifest editing, Rust transforms, change planning, and diagnostics.
- [`templates/v1/`](templates/v1/) — embedded Rust sources and SDK smoke tests.
- [`fixtures/laravel/`](fixtures/laravel/) — pinned official scaffold, SQLite probe, and end-to-end verification.
- [`docs/adr/`](docs/adr/) — feasibility evidence and design decisions.

Original code and templates are [MIT licensed](LICENSE). Generated files are yours to maintain, modify, distribute, or sublicense under the MIT terms. Retain the copyright and permission notice (generated at `src/mcp/LICENSE-MIT`) when redistributing copies or substantial portions of the templates, including in binary distributions. This does not change the license of your application, Laravel, or `rmcp`. See [CONTRIBUTING.md](CONTRIBUTING.md) for local verification.
