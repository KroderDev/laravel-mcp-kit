# Laravel MCP Kit

**Generate an MCP server for Laravel Rust. Keep the code in your app.**

[![crates.io version](https://img.shields.io/crates/v/cargo-laravel-mcp?label=crates.io)](https://crates.io/crates/cargo-laravel-mcp)
[![Latest GitHub release](https://img.shields.io/github/v/release/KroderDev/laravel-mcp-kit?label=GitHub%20release)](https://github.com/KroderDev/laravel-mcp-kit/releases/latest)
[![CI](https://github.com/KroderDev/laravel-mcp-kit/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/KroderDev/laravel-mcp-kit/actions/workflows/ci.yml)
[![Codecov](https://codecov.io/gh/KroderDev/laravel-mcp-kit/branch/main/graph/badge.svg)](https://app.codecov.io/gh/KroderDev/laravel-mcp-kit)
[![License](https://img.shields.io/github/license/KroderDev/laravel-mcp-kit)](LICENSE)

Run `cargo laravel-mcp init` in an existing Laravel Rust app to generate a standalone Model Context Protocol (MCP) server over Streamable HTTP. Your tools use the [official Rust MCP SDK (`rmcp`)](https://github.com/modelcontextprotocol/rust-sdk) and can reuse your Laravel services and database access. You can uninstall the CLI after generation.

This is a community-maintained project unaffiliated with Laravel. It targets Laravel Rust, not PHP Laravel.

![CLI demo: install the kit, initialize MCP, scaffold GetProfile, run doctor, and start the server. An MCP client calls greet and receives “Hello, Laravel!”](.github/assets/demo.gif)

## Quick start

Use an existing app based on the [supported standalone Laravel Rust 0.3.0 scaffold](#compatibility). The kit is verified on Linux with Rust `1.100.1` and `rustfmt`.

### 1. Install the Cargo subcommand

Install from [crates.io](https://crates.io/crates/cargo-laravel-mcp):

```sh
cargo install cargo-laravel-mcp --locked
```

For a source install, run `cargo install --path . --locked` from a kit checkout. [GitHub Releases](https://github.com/KroderDev/laravel-mcp-kit/releases) also provides `.crate` source archives.

### 2. Initialize MCP in your app

From your app's root, preferably with a clean working tree, preview the source, manifest, and lockfile changes:

```sh
cargo laravel-mcp init --dry-run
```

Review the diff, then apply it and run the diagnostic check:

```sh
cargo laravel-mcp init
cargo laravel-mcp doctor
```

`init` generates the integration and checks compilation. `doctor` also checks test-target compilation and boots your app to validate MCP settings without opening a listener.

### 3. Start the server and try a tool

From the same app root:

```sh
cargo run --locked -- mcp:serve
```

Connect an MCP client using **Streamable HTTP** at the printed URL (default `http://127.0.0.1:8081/mcp`). List the tools, then call `greet` with `{"name":"Laravel"}`. It returns `Hello, Laravel!`.

## Add a tool

In an initialized app:

```sh
cargo laravel-mcp add tool GetProfile
```

This creates `src/mcp/tools/get_profile.rs`, registers it with the existing tool router, and checks compilation. Replace the placeholder with your app's behavior and a description for MCP clients. Restart the server, list tools again, and call `get_profile` to verify the implementation.

## Agent skill

Install the [Laravel MCP Kit skill](https://github.com/KroderDev/laravel-mcp-kit/tree/main/skills/laravel-mcp-kit) from your app directory:

```sh
npx skills add KroderDev/laravel-mcp-kit --skill laravel-mcp-kit
```

The skill guides your coding agent through initialization, adding a `dev:mcp` watcher to `package.json`, and implementing and testing native `rmcp` tools.

For a quick local check, run the skill's [Python 3 smoke test](skills/laravel-mcp-kit/scripts/smoke.py) from the skill directory while the generated server is running. Substitute the URL it printed:

```sh
python3 scripts/smoke.py http://127.0.0.1:8081/mcp greet '{"name":"Laravel"}'
```

## Generated source

| Path | Purpose |
| --- | --- |
| `src/console/mcp.rs`, `src/config/mcp.rs` | Laravel command and settings |
| `src/mcp/` | `rmcp` server, runtime limits, app-owned authentication seam and tool router |
| `src/mcp/tools/` | Native tool definitions; implement the generated placeholders here |

Review and commit the generated source, `Cargo.toml`, and `Cargo.lock` in your app. You can uninstall the CLI after scaffolding; it is not a runtime dependency. To maintain tools by hand, define `#[tool]` methods in a `#[tool_router]` impl and compose those routes in your `ToolRouter`.

## Independent execution

![One Laravel bootstrap definition feeds separate HTTP, MCP and queue worker processes. Each replica has its own Laravel container, Tokio runtime and lifecycle.](docs/architecture/processes.svg)

The three workloads share Laravel's application bootstrap, not process memory. Run and scale them separately using your own application binary in place of `app`:

```sh
./app serve        # web process
./app mcp:serve    # MCP process
./app queue:work   # queue worker
```

The kit does not provision infrastructure. Each tool invocation gets a fresh Laravel scope with access to application services and the database. Web middleware and web-session identity do not carry over; enforce your app's policies in protected tools. Ordinary stateless MCP calls do not need replica affinity.

## Compatibility

| Laravel Rust | Official scaffold | `rmcp` | Verified toolchain |
| --- | --- | --- | --- |
| `0.3.0` | [`v0.3.0`](https://github.com/laravel/rust/tree/fbfe5334914f8dcb3808d6ca4233a80dc5bbc2a2) | `3.13.0` | Rust `1.100.1`, Linux |

Fresh `init` targets the scaffold's `app` library, single binary with an `app::configure().run()` entry point, and crates.io dependencies. Workspaces, custom bootstraps, dependency patches, and partial MCP setups are outside automatic initialization. `doctor` can check hand-written integrations in a supported package shape if they expose `mcp:serve --check`. See [`compatibility.toml`](compatibility.toml) for the baseline and the [installation and recovery guide](docs/installation.md) for CLI behavior and recovery steps.

## Configuration and deployment

The default binds to loopback, checks Host, rejects browser Origins, and sets separate HTTP and tool budgets. Non-loopback binding requires an app-supplied authentication implementation, explicit runtime opt-in, and a Host allowlist. The application resolves identities and authorizes tools using its own policies.

See [deployment and runtime configuration](docs/deployment.md) for environment variables, probes, shutdown behavior, and the requirements for external MCP authorization. Enable authentication before proxying a loopback listener. For security reporting, see [SECURITY.md](SECURITY.md).

## Verification and licensing

[Contributing](CONTRIBUTING.md) documents the CLI and official-scaffold checks. The [release review](docs/release-review.md) records evidence and limits; [ADRs](docs/adr/) record design decisions.

Laravel MCP Kit is [MIT licensed](LICENSE). As an exception to MIT's notice requirement, the kit's copyright holders permit you to use, modify, and redistribute code generated from the kit's own templates, in source or binary form, without including the kit's copyright and license notices. This exception does not affect third-party license terms.
