# Initial release review

Scope: CLI, embedded v1 templates, dependency resolution, Rust edits, install/rollback, compatibility, architecture, fixtures, and repository workflows. The reviewed upstream source is Laravel Rust `0.3.0` (official scaffold `fbfe5334914f8dcb3808d6ca4233a80dc5bbc2a2`) and `rmcp` `3.13.0`. Findings below rate operational impact, not CVSS.

## Findings and decisions

| Severity | Evidence and operational impact | Change / implementation cost |
| --- | --- | --- |
| High | SDK transport source shows `with_json_response(true)` can return SSE headers on the first progress notification. The previous HTTP permit and request deadline ended there, while SDK-spawned tools kept running. The subprocess fixture exercises progress, saturation and stream drop. | Hold a separate non-queuing tool permit until the tool future completes or is dropped; keep HTTP admission for auth/body/dispatch. Medium. |
| Medium | Rollback previously stopped on the first conflicting path; a successful build could edit a planned file without the installer noticing. The fixture changes the tool registry during compilation. | Recheck before each write and after verification. Revert independent unchanged paths and preserve divergent files with before/after snapshots. Medium. |
| Medium | Duplicate command detection missed Laravel's documented `name = "mcp:serve"` form. A CLI regression reproduced the dry run accepting it. | Detect named and positional literal command names and literal aliases before planning. Low. |
| Medium | The old command waited for listener drain only. SDK-spawned tool work was not explicitly joined; framework teardown is a separate stage. This is a source-confirmed lifecycle gap, not a demonstrated stuck stock process. | Wait for Axum and the tool permits under a shared command deadline; test active-tool shutdown by signal. Medium. |

The old loopback-only binding was a secure default, not a vulnerability. The remote gate adds a deployment option without an unauthenticated non-loopback mode. No generic auth system was added. `tracing` is a direct runtime requirement for structured lifecycle events; it already exists in the supported scaffold. Laravel owns runtime creation and signal handling; the SDK owns HTTP transport and protocol logic.

The original SQLite probe verified scoped memoization and a query but did not exercise identity separation or real Laravel service resolution. The current fixture uses concurrently active callers, a registered service and database queries, checks app-defined policy decisions, and sends calls from one initialized official client through two separate replicas. The fixture also covers pre-header saturation/timeout, progress after headers, client-disconnect behavior, unauthenticated remote startup refusal, auth/Host/Origin/body rejections, signal handling, and manual journal recovery after killing the installer during Cargo verification. See [fixture documentation](../fixtures/laravel/README.md) and [deployment limits](deployment.md).

## Release gate

- `0.1.0` is an experimental initial release; compatibility is limited to the tested matrix. Applications own generated source and migrate it explicitly.
- Use [Release Please](../CONTRIBUTING.md#licensing-and-releases) to generate the changelog and release PR. Creating the tag and GitHub release requires a separate manual dispatch after approval.
- Verify `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo package --list`, `cargo package --locked`, and both pinned scaffold variants. Check that the package contains the embedded templates, compatibility row, docs and MIT notice.
- `cargo-laravel-mcp` had no sparse-index entry when checked; recheck before publishing. Keep `publish = false` until approval. Confirm private security reporting is available before public release.
- External OAuth interoperability, non-Linux platforms, blocking and detached app work, and throughput/resource-consumption claims are outside the verified scope. SDK and framework changes require revalidation. The scaffold is pinned; its registry graph is resolved in each run and may change independently of the CLI lockfile.
