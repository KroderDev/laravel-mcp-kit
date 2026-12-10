# MCP runtime and deployment

`mcp:serve` runs as an ordinary Laravel console command. Laravel creates the Tokio runtime and boots application providers before dispatch. The command starts only its MCP listener; application-defined boot hooks still run. Configure providers accordingly if they start background work or depend on external services.

## Configuration

Set these in the Laravel app environment or its `.env`. `mcp:serve --check` validates configuration without binding; it still boots the application.

| Variable | Default | Meaning |
| --- | --- | --- |
| `MCP_BIND` | `127.0.0.1:8081` | IP and port; non-loopback requires the remote gate below. |
| `MCP_ALLOW_REMOTE` | `false` | Explicit opt-in to non-loopback binding. |
| `MCP_ALLOWED_HOSTS` | `localhost,127.0.0.1,[::1]` | Comma-separated authorities; required explicitly for non-loopback. Include a port to constrain it. |
| `MCP_ALLOWED_ORIGINS` | unset | Comma-separated `http(s)://host:port` values with explicit ports. Unset rejects all present Origins. Requests without Origin can still be accepted; this is not authentication. |
| `MCP_MAX_REQUEST_BODY_BYTES` | `1048576` | SDK body limit, 1–16777216 bytes. |
| `MCP_MAX_CONCURRENT_REQUESTS` | `32` | Concurrent HTTP dispatches through response headers, 1–1024. |
| `MCP_MAX_CONCURRENT_TOOLS` | `16` | Concurrent tool futures, 1–1024. |
| `MCP_REQUEST_TIMEOUT_MS` | `15000` | HTTP deadline through response headers, 1–300000 ms. |
| `MCP_TOOL_TIMEOUT_MS` | same as HTTP | Tool execution deadline, 1–300000 ms. |
| `MCP_SHUTDOWN_TIMEOUT_MS` | `5000` | MCP drain deadline, 1–60000 ms. |

`GET /healthz` returns `204` while the listener responds. `GET /readyz` returns `204` while accepting work and `503` if reached during drain. These endpoints bypass MCP authentication, budgets and Host/Origin checks; they expose no downstream health or application data. Restrict probe access at the network or proxy if necessary.

## Trusted internal deployments

1. Implement `authenticate(&HeaderMap)` in `src/mcp/auth.rs` using your existing identity system. Reject missing, invalid or unauthorized callers with an appropriate HTTP response. Define `Identity` with only the trusted attributes needed by tools; return success only after verification. Set `ENABLED = true` in source after integration, then rebuild. The shipped function rejects all callers if enabled as-is.
2. With the gate enabled, authentication applies to every admitted MCP HTTP request, including discovery. A native `rmcp` tool can opt into `Extension(parts): Extension<laravel::axum::http::request::Parts>` and read `parts.extensions.get::<Identity>()`. `Identity` must be `Clone + Send + Sync + 'static`. Reject missing identity for protected tools and enforce Laravel policies on each operation. Application identity and `laravel::once` state do not carry over from web middleware or the authentication scope. The integration removes Authorization and Cookie before SDK dispatch.
3. For a non-loopback listener, set `MCP_ALLOW_REMOTE=true`, an intentional `MCP_BIND`, and `MCP_ALLOWED_HOSTS` matching what reaches the listener. Use network policy and TLS or a trusted TLS-terminating proxy. Validate proxy header handling; never trust identity headers directly from clients. The same source authentication gate also protects loopback when enabled, which matters if you proxy it.

The SDK validates Host, Origin and body bounds before routing MCP. Admission and the optional header-only authentication hook run first, so their rejections can take precedence over the SDK's `403` for an invalid Origin. There is no browser CORS setup. Credentials, tool arguments and user identities should not be added to operational logs.

## External MCP authorization

The seam above is not an OAuth implementation or a claim of external MCP authorization compliance. For interoperability with external clients, implement the [current MCP authorization specification](https://modelcontextprotocol.io/specification/latest/basic/authorization) with an OAuth resource server and suitable authorization server. Configure HTTPS, protected resource metadata and discovery, `WWW-Authenticate` challenges, token validation on every authenticated HTTP request (including audience and scopes), and per-operation authorization. Do not pass a client's bearer token through to unrelated upstream services. Test with the intended external clients before exposure.

## Saturation, cancellation and shutdown

- A full HTTP budget returns `503`; a pre-header timeout returns `504`. Authentication and body intake are included. The HTTP budget does not bound TCP connections, header intake or SSE stream lifetimes; configure connection limits and header deadlines in the edge or supervisor.
- Progress can switch even a JSON-preferred response to SSE. Tool slots therefore cover the entire native tool future; full tool capacity and tool deadlines produce tool errors. SDK cancellation on request disconnect or stream drop is cooperative. Already committed writes are not undone.
- Laravel handles Ctrl+C and Unix SIGTERM. On a signal the MCP command stops admission, cancels the SDK and tools, and waits for Axum and the tool permits up to its drain deadline. Startup, signal handling and shutdown use Laravel's runtime; Laravel/provider teardown runs separately after the command. Size the supervisor grace period for both stages and use a supervisor for a hard process deadline.
- Detached tasks, blocking operations and code that never yields are outside cooperative cancellation. Avoid them in tools or manage them explicitly. Use downstream deadlines for database and network I/O. Stateless replicas need no session store or affinity for ordinary calls; resumable sessions and cross-replica cancellation are not promised. Budget shared databases and other dependencies across replicas.
