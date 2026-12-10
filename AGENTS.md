# Working on Laravel MCP Kit

- Laravel MCP Kit generates application source, not a permanent integration ecosystem. Prefer native framework conventions and existing sources of truth over generator-specific contracts.
- Generated apps use Laravel and `rmcp` directly. Keep dependency information in Cargo and test-only tooling in the repository fixtures.
- Treat `templates/` as application source. Verify Laravel APIs against `compatibility.toml` before modifying bootstrap or runtime code; record decisions in `docs/adr/`.
- Unpublished development revisions have no backward compatibility guarantees. Preserve application-owned source regardless of compatibility status.
- Follow red → green on public seams: the Cargo subcommand against the scaffold, and the official `rmcp` SDK against a real MCP subprocess. Run the pinned upstream fixture for template or bootstrap changes.
- Preserve user-owned edits. Stage a complete plan, review unsupported cases, and avoid rewriting handwritten Rust. Keep unauthenticated binds loopback-only.
- Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`. Follow `CONTRIBUTING.md` for generated-app checks.
