---
name: laravel-rust-mcp
description: >-
  Set up and use Laravel MCP Kit in an existing Laravel Rust application.
  Use this skill when asked to install cargo-laravel-mcp, initialize an MCP server,
  add or fix a dev:mcp watcher or integrate it into package.json, create or register
  a native rmcp tool, or verify that mcp:serve starts and tools can be called.
  This targets Laravel Rust, not PHP Laravel or generic MCP client configuration.
license: MIT
---

# Laravel Rust MCP

Run project commands in the **target Laravel Rust app root**, not in the kit checkout. The kit generates app-owned Rust source and Cargo changes. After initialization, `mcp:serve` is an app command and does not need the kit CLI at runtime.

## Install and initialize

1. Inspect the app's `Cargo.toml`, `Cargo.lock` (if present), `src/main.rs`, and existing MCP modules. Fresh `init` is verified on Linux with Rust `1.100.1` and `rustfmt`, targeting the standalone Laravel Rust `0.3.0` scaffold (`app` library, one binary, and `app::configure().run()`). The app must resolve `laravel` `0.3.0` from crates.io; the kit adds `rmcp` `3.13.0`. Workspaces, custom bootstraps, dependency patches, and partial MCP integrations are outside automatic initialization. Check the compatibility notes for the installed kit version if it differs from this baseline.
2. Check for the CLI with `cargo laravel-mcp --version`. If missing, install it with `cargo install cargo-laravel-mcp --locked`. For a local kit checkout instead, run `cargo install --path . --locked` **in the kit checkout**, then return to the app. If Cargo cannot find the installed subcommand, check that Cargo's binary directory is on `PATH`.
3. Review pending app changes before editing and preserve any work already in progress. Preview and inspect the proposed source, manifest, and lockfile changes before applying them:

   ```sh
   cargo laravel-mcp init --dry-run
   cargo laravel-mcp init
   cargo laravel-mcp doctor
   ```

   The dry run leaves app files untouched, but Cargo may populate its cache. `doctor` checks the resolved dependencies, runs Cargo checks on the app and its test targets, then boots app providers in `mcp:serve --check` mode without binding. It does not invoke tools.

If MCP already exists, inspect it and use `doctor` when supported. A repeat `init` leaves recognized integrations alone; it does not repair or upgrade them. If `init` refuses the project, report the actual reason instead of forcing dependency changes or overwriting source. If `.laravel-mcp-recovery/` exists, follow `RECOVER.txt` and the [recovery guide](https://github.com/KroderDev/laravel-mcp-kit/blob/main/docs/installation.md#after-a-failed-or-interrupted-write) before retrying.

## Add MCP to the app's dev scripts

For MCP alone, run `cargo run --locked -- mcp:serve`. It runs independently of web, queue, Reverb, and Vite. Add JavaScript tooling only if the user wants auto-restart or a combined dev command.

- Inspect `package.json`, its scripts, and the app's package manager (`packageManager` or lockfile). Merge into `scripts` without replacing unrelated entries. Reuse installed `nodemon` and `concurrently`; if needed, add only the missing dev dependencies using the app's package manager (for example, `pnpm add -D nodemon concurrently` if both are missing).
- Add `dev:mcp` to watch Rust, migrations, schema, Cargo files, and `.env`. The delay batches edits, and `SIGTERM` lets the MCP server drain on restart. If expected watch paths differ, adapt them to the app. Keep `.env` contents and credentials out of output and logs.
- If the user wants MCP in `dev`, append `dev:mcp` to the existing process list and keep names, commands, and colors aligned. Use the app's existing package manager and preserve its processes, flags, and any setup steps. Only run `dev:reverb` or another service if the app actually defines it. Keep the patch idempotent: do not add MCP twice.

Example `package.json` fragment for a pnpm app that already has `dev:server`, `dev:queue`, `dev:reverb`, and `dev:vite`:

```json
{
  "scripts": {
    "dev:mcp": "nodemon --watch src --watch database/migrations --watch database/schema --watch Cargo.toml --watch Cargo.lock --watch .env --ext rs,sql,toml,lock,env --delay 300ms --signal SIGTERM --exec \"cargo run --locked --quiet -- mcp:serve\"",
    "dev": "concurrently --kill-others --names server,queue,reverb,vite,mcp --prefix-colors blue,green,yellow,magenta,cyan \"pnpm run dev:server\" \"pnpm run dev:queue\" \"pnpm run dev:reverb\" \"pnpm run dev:vite\" \"pnpm run dev:mcp\""
  }
}
```

In that example, `pnpm run dev:mcp` starts MCP with auto-restart and `pnpm run dev` starts all five processes. The combined command starts them in parallel, not in readiness order. Its `--kill-others` flag stops the other processes when one exits, so check app prerequisites and use the MCP-only script to isolate startup problems.

## Create and implement a tool

1. In an initialized app, scaffold the requested tool. For example:

   ```sh
   cargo laravel-mcp add tool GetProfile
   ```

   This checks compilation, creates `src/mcp/tools/get_profile.rs`, and adds the module and `Server::get_profile_routes()` to `src/mcp/tools/mod.rs`. Use a name of 1–64 ASCII letters, digits, or underscores starting with a letter; the CLI normalizes it to snake case. Edit an existing tool in place instead of trying to scaffold it again.
2. Replace `Tool implementation pending` and the starter description with the actual behavior and a description of what the caller can do. For structured inputs, copy the pattern in the app's `src/mcp/tools/example.rs`: derive `serde::Deserialize` and `schemars::JsonSchema` for the input struct, use `#[serde(crate = "rmcp::serde")]` with the SDK re-export, and receive it as `Parameters<Input>` in the tool method. For `get_profile`, use the app's real identifier and profile lookup, return only the requested fields the caller may see, and handle invalid input or missing records explicitly.
3. Reuse the app's actions, services, and policies instead of moving domain logic into the tool. Laravel provides a fresh scope for each invocation, but web middleware and web session identity do not carry over. Enforce authorization inside tools that access protected data or change state.
4. If the CLI cannot edit a custom router, follow the app's existing native `rmcp` pattern. Declare the module, define a `#[tool]` method inside `#[tool_router(router = get_profile_routes, vis = "pub(super)")] impl Server`, and compose `Server::get_profile_routes()` with the existing routes. There is no separate kit registry.

## Verify the result

1. Run `cargo laravel-mcp doctor` in the app. After script changes, also check that `package.json` parses and every referenced script and executable exists.
2. Start the MCP process directly or via `dev:mcp`, keeping the default loopback bind for local work. Connect a **Streamable HTTP** MCP client to the actual listener URL (default `http://127.0.0.1:8081/mcp`). List tools and call the new tool with representative input. In a fresh integration, a baseline call to `greet` with `{"name":"Laravel"}` returns `Hello, Laravel!`. A readiness probe (`GET /readyz`) only confirms the listener is accepting work; it does not exercise discovery or a tool call.
3. Report what changed and which checks actually ran. If a live call is blocked by missing services, credentials, or a client, distinguish that from a compile or configuration failure.

See the [installation guide](https://github.com/KroderDev/laravel-mcp-kit/blob/main/docs/installation.md) for command behavior and [deployment guide](https://github.com/KroderDev/laravel-mcp-kit/blob/main/docs/deployment.md) for runtime settings and authentication.
