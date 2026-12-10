# Working on Laravel MCP Kit

- Preserve the source-first contract: generated apps use Laravel and `rmcp` directly and never require this CLI at runtime.
- Treat `templates/v1/` as application source. Verify Laravel APIs against the published row before modifying bootstrap or runtime code; record decisions in `docs/adr/`.
- Follow red → green on public seams: the Cargo subcommand against the scaffold, and the official `rmcp` SDK against a real MCP subprocess. Run the pinned upstream fixture for template or bootstrap changes.
- Preserve user-owned edits. Stage a complete plan, review unsupported cases, and avoid rewriting handwritten Rust. Keep unauthenticated binds loopback-only.
- Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`. Follow `CONTRIBUTING.md` for generated-app checks.
