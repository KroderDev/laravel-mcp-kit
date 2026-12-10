# Laravel MCP Kit

**Own your MCP integration.**

[![CI](https://github.com/KroderDev/laravel-mcp-kit/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/KroderDev/laravel-mcp-kit/actions/workflows/ci.yml)

Source-first MCP scaffolding for Laravel Rust. Generate native integrations powered by the [official Rust MCP SDK (`rmcp`)](https://github.com/modelcontextprotocol/rust-sdk), with shared application bootstrap, a dedicated MCP process, and independent horizontal scaling.

![One Laravel bootstrap definition feeds separate HTTP, MCP and queue worker processes. Each replica has its own Laravel container, Tokio runtime and lifecycle.](docs/architecture/processes.svg)

The processes share application code, not memory. Scale or restart MCP replicas independently of web and queue workloads. The replica counts are illustrative; the kit does not provision Kubernetes resources.

## Quick start

This community-maintained project is unaffiliated with Laravel. The initial release is experimental and the crate is not yet published. Install from this checkout with Rust 1.100.1 and `rustfmt`:

```sh
cargo install --path . --locked
```

In a supported Laravel Rust app, from a clean working tree:

```sh
cargo laravel-mcp init --dry-run      # preview the source, manifest and lockfile changes
cargo laravel-mcp init               # generate the integration and verify compilation
cargo laravel-mcp doctor             # compile and check settings without binding
cargo laravel-mcp add tool GetProfile # add a native rmcp tool to the router
cargo test --locked --test mcp_smoke  # official SDK client against a subprocess
```

Start the MCP command with `cargo run -- mcp:serve` in the supported single-binary scaffold. Connect a Streamable HTTP client to `http://127.0.0.1:8081/mcp` and call `greet` with `{"name":"Laravel"}`.

## Independent execution

The generated `mcp:serve` command uses Laravel's native bootstrap, just as `serve` and `queue:work` do. Run the workloads separately, substituting your application binary name for `app`:

```sh
./app serve        # web process
./app mcp:serve    # MCP process; does not require the web process
./app queue:work   # queue worker
```

Each tool invocation enters a fresh Laravel context with access to application services and the database. Web middleware and web session identity do not carry over. Stateless Streamable HTTP requires no replica affinity for the tested tool calls.

## Generated source

| Path | Purpose |
| --- | --- |
| `src/console/mcp.rs`, `src/config/mcp.rs` | Laravel command and settings |
| `src/mcp/` | `rmcp` server, runtime limits, app-owned authentication seam and tool router |
| `src/mcp/tools/` | Native tool definitions; implement the generated placeholders here |
| `tests/mcp_smoke.rs` | Discovery and invocation through the official SDK |
| `.laravel-mcp.toml` | Installed template revision and baseline metadata |

Review and commit the generated code, manifest and lockfile in your app. It builds without Laravel MCP Kit installed. `init` preserves existing edits; it does not upgrade templates. See the [installation and recovery guide](docs/installation.md) for conflict handling and interrupted writes.

## Compatibility

| Laravel Rust | Official scaffold | `rmcp` | Verified toolchain |
| --- | --- | --- | --- |
| `0.3.0` | [`v0.3.0`](https://github.com/laravel/rust/tree/fbfe5334914f8dcb3808d6ca4233a80dc5bbc2a2) | `3.13.0` | Rust `1.100.1`, Linux |

The CLI expects the scaffold's `app` library, `app::configure().run()` entry point, and ordinary registry dependencies. Workspaces, custom bootstraps, dependency patches and preexisting `rmcp` integrations are outside automatic initialization. See [`compatibility.toml`](compatibility.toml).

## Configuration and deployment

The default binds to loopback, checks Host, rejects browser Origins, and sets separate HTTP and tool budgets. Non-loopback binding requires an app-supplied authentication implementation, explicit runtime opt-in, and a Host allowlist. The application resolves identities and authorizes tools using its own policies.

See [deployment and runtime configuration](docs/deployment.md) for environment variables, probes, shutdown behavior, and the requirements for external MCP authorization. Enable authentication before proxying a loopback listener. For security reporting, see [SECURITY.md](SECURITY.md).

## Verification and licensing

[Contributing](CONTRIBUTING.md) documents the CLI and official-scaffold checks. The [release review](docs/release-review.md) records evidence and limits; [ADRs](docs/adr/) record design decisions.

The CLI and templates are [MIT licensed](LICENSE). Keep the notice at `src/mcp/LICENSE-MIT` when redistributing generated material under those terms, including in binary distributions.
