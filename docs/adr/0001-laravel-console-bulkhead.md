# 0001 — A native Laravel console command is the process boundary

Status: Accepted for the initial compatibility row (Laravel Rust 0.3.0 and rmcp 3.13.0).

## Verified upstream contracts

- The [Laravel application skeleton v0.3.0](https://github.com/laravel/rust/tree/v0.3.0) ships an `app` library and a synchronous `main` that calls `app::configure().run()`. The [published framework](https://docs.rs/laravel-rust/0.3.0/laravel/) starts its Tokio runtime and boots the application before dispatching a command. `serve` is the default; `queue:work` is a separate command.
- The [console guide](https://laravel.com/rust/docs/console#registering-commands) describes discovery of `#[command]` functions compiled into the application library. The macro supports injected `&Application`, `&mut Console` and `Section<T>`. This is the public extension point: only module declarations are added to the existing bootstrap. A package/service-provider integration would defeat source ownership; a separate entry point would duplicate framework lifecycle work.
- `Application::scope` creates a new Laravel task-local context without an HTTP request. Enter it inside every tool dispatch, not around the listener or command. Scoped services, config and database helpers work there. Web middleware, sessions and the authenticated web user do not transfer; applications must authenticate MCP callers and use their policies explicitly.
- The [official SDK](https://github.com/modelcontextprotocol/rust-sdk) provides `StreamableHttpService`, `NeverSessionManager`, `RequestContext` and native `ToolRouter` composition. Stateless JSON replies need no replica affinity or shared session store. Laravel re-exports Axum. No protocol code or framework internals need modification.
- The [MCP transport spec](https://modelcontextprotocol.io/specification/) calls for Origin validation and loopback binding for local servers. Keep SDK host checks, reject browser Origins by default, and refuse non-loopback binds. Public deployments require intentional application-specific authentication/authorization and TLS, including when reverse-proxying a loopback listener.

## Consequences and open questions

Web, worker and MCP processes share the bootstrap definition, not memory, listener, or lifecycle. This is a [bulkhead](https://learn.microsoft.com/en-us/azure/architecture/patterns/bulkhead); underlying services like the database remain shared and still need capacity planning. Use one process-local concurrency budget and a bounded shutdown. A dropped async tool future cannot roll back already committed writes or stop detached/blocking work. Cross-replica cancellation of an independent stateless POST is not promised.

Retest for each compatibility row. No guarantees for workspace/git Laravel dependencies, other scaffold shapes, first-party MCP extensions, or stateful MCP features such as resumable streams. The reference fixture uses the tagged official scaffold with SQLite in place of its network service defaults. No community package implementation is used.
