# 0002 — Detect app-owned integrations and stage edits before writing

Status: Accepted.

## Decision

- Embed one set of source files in the Cargo subcommand. `compatibility.toml` is a maintainer-side record of the scaffold and dependency versions tested for new generation. Do not copy template provenance or dependency versions into an installation record.
- Discover projects and the resolved dependency graph through Cargo metadata. Preserve existing lock identities; stage a prospective manifest and lock in an isolated directory; edit TOML structurally. Reject configurations the isolated resolution cannot reproduce rather than silently upgrading or downgrading the project.
- Generate ordinary application modules and native `rmcp` routers with no CLI runtime dependency. Use `syn` to detect literal Laravel command registrations, reject scaffold collisions, and make localized router edits without reprinting handwritten code. Cargo metadata checks dependencies and features; compilation and the native `--check` mode cover behavior syntax alone cannot establish. Keep SDK client tests and their dependencies in the fixtures.
- Lock the project before Cargo discovery. Prepare and publish the journal before applying atomic per-file writes. Recheck before publishing and after compilation; roll back only paths that still match the installer's writes. Retire the journal before deleting it. `--dry-run` shows the plan without applying it or building the project.

## Alternatives and trade-offs

| Option | Trade-off |
| --- | --- |
| **No marker (chosen)** | Cargo and application source describe the live integration. A manual integration can pass diagnostics. Source inspection is deliberately limited; unrecognized shapes require manual edits, and `init` does not try to regenerate existing code. |
| Optional template provenance | Can record where source started, but says nothing about its current state. Git history and the MIT notice already cover change history and attribution. |
| Mandatory installation metadata | Provides a fast origin check, but makes app-owned code depend on generator state. A revision cannot prove source is unchanged, and stored versions can disagree with Cargo. It does not replace syntax checks, compilation, or recovery. |

## Generated artifact audit

| Artifact | Reason to keep or remove it |
| --- | --- |
| `src/console/mcp.rs`, `mod mcp` declarations, `src/config/mcp.rs` | Laravel integration: share the bootstrap and use native command discovery and `Section` configuration. `MCP_*` settings control runtime policy; they do not configure the installer. `--check` gives operators a configuration probe that does not bind a listener. |
| `src/mcp/{mod,runtime,server,context,auth,error}.rs` | Protocol and runtime safety: native Streamable HTTP and tool dispatch, per-call Laravel scopes, app-owned authentication, explicit network boundaries and failure responses, separate concurrency budgets, deadlines and bounded shutdown. |
| `src/mcp/tools/{mod,example}.rs` | Maintainability: a working typed example and ordinary `ToolRouter` composition. Apps can move, rename or delete the example and compose their own routes. Only the optional source editor expects a recognizable layout. |
| `Cargo.toml` and `Cargo.lock` changes | Direct dependencies and required features are declared in Cargo. Keep `rmcp` (server, macros, Streamable HTTP), `tokio` (net, macros, sync, time), `tokio-util` (rt), and `tracing` (std). Use Laravel's Axum and rmcp's Serde/Schemars re-exports rather than adding another direct dependency. |
| `src/mcp/LICENSE-MIT` | Preserves the copyright and license notice for copied template code in one file. `init` and `add tool` generate Rust source without per-file license headers or references. |
| SDK smoke test and subprocess helper | Useful for verifying the templates, not required in every app. Moved to the fixtures along with the dev-only rmcp client feature and Rustls provider. |
| Installation marker | Exclusively used by the generator; removed. |

The journal supports [manual recovery](../installation.md#after-a-failed-or-interrupted-write), not atomic installation across multiple files. The lock coordinates kit commands. Cargo and external writers are outside the plan.
