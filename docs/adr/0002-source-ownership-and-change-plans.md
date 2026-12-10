# 0002 — Stage changes before editing the application

Status: Accepted.

## Decision

- Embed one template set in the Cargo subcommand. The `0.1.0` baseline is `r1`, recorded with the supported dependency versions in `.laravel-mcp.toml`. The marker identifies the starting point, not the current contents of app-owned files. Reject unsupported markers without rewriting the integration.
- Discover projects and the resolved dependency graph through Cargo metadata. Preserve existing lock identities; stage a prospective manifest and lock in an isolated directory; edit TOML structurally. Reject configurations the isolated resolution cannot reproduce rather than silently upgrading or downgrading the project.
- Generate ordinary application modules and native `rmcp` routers with no CLI runtime dependency. Use `syn` to recognize the scaffold and router and make localized edits without reprinting handwritten code. A marked installation is not regenerated; conflicting files or registrations require manual reconciliation.
- Lock the project before Cargo discovery. Prepare and publish the journal before applying atomic per-file writes. Recheck before publishing and after compilation; roll back only paths that still match the installer's writes. Retire the journal before deleting it. `--dry-run` shows the plan without applying it or building the project.

## Consequences

The journal supports [manual recovery](../installation.md#after-a-failed-or-interrupted-write), not atomic installation across multiple files. The lock coordinates kit commands. Cargo and external writers are outside the plan.
