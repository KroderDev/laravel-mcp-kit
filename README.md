# Laravel MCP Kit

**Own your MCP integration.**

[![crates.io version](https://img.shields.io/crates/v/cargo-laravel-mcp?label=crates.io)](https://crates.io/crates/cargo-laravel-mcp)
[![Latest GitHub release](https://img.shields.io/github/v/release/KroderDev/laravel-mcp-kit?label=GitHub%20release)](https://github.com/KroderDev/laravel-mcp-kit/releases/latest)
[![CI](https://github.com/KroderDev/laravel-mcp-kit/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/KroderDev/laravel-mcp-kit/actions/workflows/ci.yml)
[![Codecov](https://codecov.io/gh/KroderDev/laravel-mcp-kit/branch/main/graph/badge.svg)](https://app.codecov.io/gh/KroderDev/laravel-mcp-kit)
[![License](https://img.shields.io/github/license/KroderDev/laravel-mcp-kit)](LICENSE)

Source-first MCP scaffolding for Laravel Rust. Generate native integrations powered by the [official Rust MCP SDK (`rmcp`)](https://github.com/modelcontextprotocol/rust-sdk), with shared application bootstrap, a dedicated MCP process, and independent horizontal scaling.

![One Laravel bootstrap definition feeds separate HTTP, MCP and queue worker processes. Each replica has its own Laravel container, Tokio runtime and lifecycle.](docs/architecture/processes.svg)

The processes share application code, not memory. Scale or restart MCP replicas independently of web and queue workloads. The replica counts are illustrative; the kit does not provision Kubernetes resources.

## Quick start

This community-maintained project is unaffiliated with Laravel. Use Rust 1.100.1 and `rustfmt` on Linux. Install from [crates.io](https://crates.io/crates/cargo-laravel-mcp):

```sh
cargo install cargo-laravel-mcp --locked
```

The `.crate` source archives are also available from [GitHub Releases](https://github.com/KroderDev/laravel-mcp-kit/releases). To install from a local checkout instead:

```sh
cargo install --path . --locked
```

In a supported Laravel Rust app, from a clean working tree:

```sh
cargo laravel-mcp init --dry-run      # preview the source, manifest and lockfile changes
cargo laravel-mcp init               # generate the integration and verify compilation
cargo laravel-mcp doctor             # compile and check settings without binding
cargo laravel-mcp add tool GetProfile # add a native rmcp tool to the router
```

Start the MCP command with `cargo run -- mcp:serve` in the supported single-binary scaffold. Connect a Streamable HTTP client to `http://127.0.0.1:8081/mcp` and call `greet` with `{"name":"Laravel"}`.

## Agent skill

Install the [Laravel Rust MCP skill](https://github.com/KroderDev/laravel-mcp-kit/tree/main/skills/laravel-rust-mcp) from your Laravel Rust app directory:

```sh
npx skills add KroderDev/laravel-mcp-kit --skill laravel-rust-mcp
```

The skill guides your coding agent through installing the Cargo CLI, initializing MCP, wiring `dev:mcp` into `package.json`, and creating and verifying native `rmcp` tools.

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

Review and commit the source, `Cargo.toml`, and `Cargo.lock` in your app. There is no installer marker or runtime dependency on the kit. You can uninstall the CLI and maintain tools directly: define `#[tool]` methods in a `#[tool_router]` impl and compose those routes in your `ToolRouter`.

Laravel MCP Kit generates application source, not a permanent integration ecosystem. Prefer native framework conventions and existing sources of truth over generator-specific contracts. See the [installation and recovery guide](docs/installation.md) for what the optional CLI can diagnose and safely edit.

## Compatibility

| Laravel Rust | Official scaffold | `rmcp` | Verified toolchain |
| --- | --- | --- | --- |
| `0.3.0` | [`v0.3.0`](https://github.com/laravel/rust/tree/fbfe5334914f8dcb3808d6ca4233a80dc5bbc2a2) | `3.13.0` | Rust `1.100.1`, Linux |

Fresh `init` targets the scaffold's `app` library, `app::configure().run()` entry point, and ordinary registry dependencies. Workspaces, custom bootstraps, dependency patches, and partial MCP setups are outside automatic initialization. `doctor` can check hand-written integrations in a supported package shape if they expose `mcp:serve --check`. See [`compatibility.toml`](compatibility.toml) for the baseline used by fresh `init`.

## Configuration and deployment

The default binds to loopback, checks Host, rejects browser Origins, and sets separate HTTP and tool budgets. Non-loopback binding requires an app-supplied authentication implementation, explicit runtime opt-in, and a Host allowlist. The application resolves identities and authorizes tools using its own policies.

See [deployment and runtime configuration](docs/deployment.md) for environment variables, probes, shutdown behavior, and the requirements for external MCP authorization. Enable authentication before proxying a loopback listener. For security reporting, see [SECURITY.md](SECURITY.md).

## Verification and licensing

[Contributing](CONTRIBUTING.md) documents the CLI and official-scaffold checks. The [release review](docs/release-review.md) records evidence and limits; [ADRs](docs/adr/) record design decisions.

Laravel MCP Kit is [MIT licensed](LICENSE). As an exception to MIT's notice requirement, the kit's copyright holders permit you to use, modify, and redistribute code generated from the kit's own templates, in source or binary form, without including the kit's copyright and license notices. This exception does not affect third-party license terms.
