---
name: laravel-mcp-kit
description: >-
  Set up and use Laravel MCP Kit in an existing Laravel Rust application.
  Use this skill when asked to install cargo-laravel-mcp, initialize an MCP server,
  add or fix a dev:mcp watcher or integrate it into package.json, create or register
  a native rmcp tool, or verify that mcp:serve starts and tools can be called.
  This targets Laravel Rust, not PHP Laravel or generic MCP client configuration.
license: MIT
---

# Laravel MCP Kit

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

- Inspect `package.json`, its scripts, and the app's package manager (`packageManager` or lockfile). Check the actual executable and version against the project's requirements: a shim or older npm may fail on the scaffold's overrides. Use a compatible release rather than regenerating the lockfile. Reuse `nodemon` and `concurrently`; add only missing dev dependencies with the app's package manager.
- Add `dev:mcp` to watch Rust, migrations, schema, Cargo files, and `.env`. The delay batches edits, and `SIGTERM` lets the MCP server drain on restart. If expected watch paths differ, adapt them to the app. Keep `.env` contents and credentials out of output and logs.
- If the user wants MCP in `dev`, append `dev:mcp` to the existing process list and keep names, commands, and colors aligned. Use the app's existing package manager and preserve its processes, flags, and any setup steps. Only run `dev:reverb` or another service if the app actually defines it. Keep the patch idempotent: do not add MCP twice.

Merge these two entries into the stock npm scaffold's existing `scripts`. For pnpm or other layouts, adapt the runner and preserve the existing services:

```json
{
  "scripts": {
    "dev:mcp": "nodemon --watch src --watch database/migrations --watch database/schema --watch Cargo.toml --watch Cargo.lock --watch .env --ext rs,sql,toml,lock,env --delay 300ms --signal SIGTERM --exec \"cargo run --locked --quiet -- mcp:serve\"",
    "dev": "concurrently --kill-others --names server,queue,vite,mcp --prefix-colors blue,green,magenta,cyan \"npm run dev:server\" \"npm run dev:queue\" \"npm run dev:vite\" \"npm run dev:mcp\""
  }
}
```

Exercise `npm run dev:mcp` in isolation. `npm run dev` starts all four processes in parallel and `--kill-others` stops them when one exits. To verify a restart, save an intended Rust edit, wait for a new listening message, and repeat the live check below. Check that the old listener stopped. Use a disposable app with an existing dummy `.env` for environment reload tests.

## Create and implement a tool

1. In an initialized app, scaffold the requested tool. For example:

   ```sh
   cargo laravel-mcp add tool GetProfile
   ```

   This checks compilation, creates `src/mcp/tools/get_profile.rs`, and adds the module and `Server::get_profile_routes()` to `src/mcp/tools/mod.rs`. Start with an ASCII letter and use only ASCII letters, digits, or underscores. Both the input and its snake_case form must fit in 64 characters. Avoid Rust keywords (including `gen` in 2024), `lib`, and `mod`. A module or tool name collision is not a custom router: edit the existing implementation or choose a distinct name.
2. Replace `Tool implementation pending` and the starter description with the actual behavior and a description of what the caller can do. For structured inputs, copy the pattern in the app's `src/mcp/tools/example.rs`: derive `serde::Deserialize` and `schemars::JsonSchema` for the input struct, use `#[serde(crate = "rmcp::serde")]` with the SDK re-export, and receive it as `Parameters<Input>` in the tool method. For `get_profile`, use the app's real identifier and profile lookup, return only the requested fields the caller may see, and handle invalid input or missing records explicitly.
3. Reuse the app's actions, services, and policies. Laravel provides a fresh scope for each invocation, but web middleware and web session identity do not carry over. Enforce authorization inside tools. For async lookups, input validation, safe failures and testing with SQLite, see [database tools](references/database-tools.md).
4. If the CLI cannot edit a custom router, follow the app's existing native `rmcp` pattern. Declare the module, define a `#[tool]` method inside `#[tool_router(router = get_profile_routes, vis = "pub(super)")] impl Server`, and compose `Server::get_profile_routes()` with the existing routes. There is no separate kit registry.

## Verify the result

1. Run `cargo laravel-mcp doctor` in the app. After script changes, also check that `package.json` parses and every referenced script and executable exists. Neither `doctor` nor `GET /readyz` tests a tool or its database access.
2. Start `mcp:serve` directly or via `dev:mcp`. For isolated checks use `MCP_BIND=127.0.0.1:0 cargo run --locked -- mcp:serve` to pick a free loopback port. Copy the actual `MCP listening on …/mcp` URL, including the port, after each start.
3. Use a **Streamable HTTP** MCP client to list tools and call the requested one with safe test data. For the generated, unauthenticated local JSON server, [smoke.py](scripts/smoke.py) does this with just Python 3. In another terminal, set `SKILL_DIR` to the directory containing this `SKILL.md` and `URL` to the printed URL:

   ```sh
   python3 "$SKILL_DIR/scripts/smoke.py" "$URL" greet '{"name":"Laravel"}'
   ```

   Expect `greet` in `tools` and `Hello, Laravel!` in `result.content`. Substitute the new tool's snake_case name and JSON object. Check the actual content and `isError` for valid, missing and invalid input. The script exits nonzero for HTTP, protocol, discovery or tool errors and still prints the tool result on `isError: true`. Use a full client for authenticated or streaming servers. Avoid secrets in arguments and output.
4. Stop any temporary server or watcher you started. Report what changed and which checks ran; distinguish a blocked live call from a compile or configuration failure.

See the [installation guide](https://github.com/KroderDev/laravel-mcp-kit/blob/main/docs/installation.md) for command behavior and [deployment guide](https://github.com/KroderDev/laravel-mcp-kit/blob/main/docs/deployment.md) for runtime settings and authentication.
