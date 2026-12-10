# Initial release review

The `0.1.0` baseline targets Laravel Rust `0.3.0` (official scaffold `fbfe5334914f8dcb3808d6ca4233a80dc5bbc2a2`) and `rmcp` `3.13.0`.

## Implementation and evidence

- The installer locks the project, journals before applying, and rolls back only unchanged paths. CLI and fixture tests cover duplicate literal Laravel command registration, competing commands, permission and compile failures, concurrent edits, and interrupted recovery.
- Both fixtures assert the application has no installer marker, generated test harness, or kit dependency. Stock builds and checks the application with the CLI off `PATH` and verifies SDK discovery and invocation. SQLite checks repeat initialization, diagnostics on a manually composed router, and write-free refusal when `add tool` cannot safely edit it.
- The SDK can return SSE headers on the first progress notification, before the tool future completes. The runtime budgets HTTP and tool work separately, and drains the listener and active tools under one command deadline. Subprocess tests cover saturation, deadlines, progress, disconnects, and active-tool shutdown.
- Non-loopback binding requires application authentication. The SQLite fixture checks application-defined policy, request-local services and database queries across callers, and calls through two replicas from one initialized SDK client. See [fixture documentation](../fixtures/laravel/README.md) and [deployment limits](deployment.md).

## Release gate

- `0.1.0` is the first release baseline. Compatibility is limited to the verified scaffold and dependencies. Applications own their generated source.
- [Release Please](../CONTRIBUTING.md#licensing-and-releases) generates the changelog and release PR on pushes to `main`. After the release PR is approved and merged, the resulting push automatically creates the tag and publishes to GitHub Releases and crates.io.
- Verify `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo package --list`, `cargo package --locked`, and both pinned scaffold variants. Check that the package contains the embedded templates, `compatibility.toml`, docs and MIT notice.
- Before the first publish, confirm that `cargo-laravel-mcp` is available on crates.io and that private security reporting is available on GitHub.
- External OAuth interoperability, non-Linux platforms, blocking and detached app work, and throughput/resource-consumption claims are outside the verified scope. SDK and framework changes require revalidation. The scaffold is pinned; its registry graph is resolved in each run and may change independently of the CLI lockfile.
