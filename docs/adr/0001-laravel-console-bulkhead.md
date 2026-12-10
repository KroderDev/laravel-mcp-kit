# 0001 — A native Laravel console command is the process boundary

Status: Accepted for Laravel Rust 0.3.0 and `rmcp` 3.13.0.

## Verified upstream contracts

- The [Laravel application skeleton v0.3.0](https://github.com/laravel/rust/tree/v0.3.0) ships an `app` library and a synchronous `main` that calls `app::configure().run()`. The [published framework](https://docs.rs/laravel-rust/0.3.0/laravel/) starts its Tokio runtime and boots the application before dispatching a command. `serve` is the default; `queue:work` is a separate command.
- The [console guide](https://laravel.com/rust/docs/console#registering-commands) describes discovery of `#[command]` functions compiled into the application library. The macro supports injected `&Application`, `&mut Console` and `Section<T>`. This is the public extension point: only module declarations are added to the existing bootstrap. A package/service-provider integration would defeat source ownership; a separate entry point would duplicate framework lifecycle work.
- `Application::scope` creates a new Laravel task-local context without an HTTP request. Enter it inside every tool dispatch, not around the listener or command. Scoped services, config and database helpers work there. Web middleware, sessions and the authenticated web user do not transfer; applications must authenticate MCP callers and use their policies explicitly.
- The [official SDK](https://github.com/modelcontextprotocol/rust-sdk) provides `StreamableHttpService`, `NeverSessionManager`, `RequestContext` and native `ToolRouter` composition. Stateless calls need no replica affinity or shared session store. Laravel re-exports Axum. No protocol code or framework internals need modification.
- The [MCP transport spec](https://modelcontextprotocol.io/specification/) calls for Origin validation and loopback binding for local servers. Keep SDK host checks and reject browser Origins by default. Non-loopback requires a source-enabled (default-deny) authentication hook, explicit opt-in and an explicit Host allowlist. The hook verifies identity per request; each tool applies app policy. External deployments have [additional authorization requirements](../deployment.md#external-mcp-authorization).

## Consequences

Web, worker and MCP processes share the bootstrap definition, not memory, listener, or lifecycle. This is a [bulkhead](https://learn.microsoft.com/en-us/azure/architecture/patterns/bulkhead); underlying services like the database remain shared and still need capacity planning. The 3.13.0 SDK can return SSE headers on the first progress notification even when JSON is preferred. The HTTP budget ends at response headers; a separate tool budget covers the full tool future. The command uses `Console::trap_shutdown()` and waits for Axum and tool permits within the MCP drain deadline; Laravel teardown follows separately. A dropped async tool future cannot roll back already committed writes or stop detached/blocking work. Cross-replica cancellation of an independent stateless POST is not promised.

The reference fixtures use the pinned official scaffold, with both stock features and an SQLite variant. Workspaces, git dependencies, other scaffold shapes, first-party MCP extensions, and stateful MCP features such as resumable streams are outside the verified scope.
