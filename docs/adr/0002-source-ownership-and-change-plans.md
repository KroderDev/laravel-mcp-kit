# 0002 — Stage changes before editing the application

Status: Accepted for template v1.

## Decision

- Embed versioned templates into the Cargo subcommand. Generate ordinary application modules and native `rmcp` routers; generated code has no connection to this repository at runtime. The marker identifies the template generation, not a checksum or ownership claim over the application.
- Discover projects and the resolved dependency graph through Cargo metadata. Preserve existing lock identities; stage a prospective manifest and lock in an isolated directory; edit TOML structurally. Reject configurations the isolated resolution cannot reproduce rather than silently upgrading or downgrading the project.
- Use `syn` to recognize the supported scaffold and tool router. Insert localized edits without reprinting handwritten code. Conflicting unmarked files or registrations require manual reconciliation. A marked installation is not regenerated.
- Compute the complete plan before writing. Journal both the original and planned content before applying, recheck before each write, persist per file, and recheck after compilation. On failure revert each unchanged installed path independently, leaving conflicting files and the journal for manual recovery. `--dry-run` shows the plan without applying it or building the project.

## Consequences

The journal is a manual recovery aid after interruption, not a filesystem transaction. Avoid concurrent editing; Cargo caches, build outputs and external effects of app code are outside the plan. Dry runs may populate Cargo's global cache. During verification, Cargo uses the application toolchain and executes normal app build scripts.

Keep the shape-specific code in the bootstrap and source transformations. A future official Laravel extension point can replace those edits without changing source ownership. Alternate workspaces, pre-integrated applications and layout migrations need their own compatibility work and tests.
