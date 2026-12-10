# 0002 — Stage changes before editing the application

Status: Accepted.

## Decision

- Embed versioned templates into the Cargo subcommand. Generate ordinary application modules and native `rmcp` routers; generated code has no connection to this repository at runtime. Identify each distributed generation baseline with an immutable revision (`r1`, then `r2`, etc.), independent of CLI SemVer and the integer marker schema. The compatibility row explicitly pairs a template revision with tested dependency versions. A numbered revision is easier to review than a content hash and does not imply semantic compatibility or require reproducing application-specific substitutions and formatting.
- Change the revision when intentionally changing the generated baseline (including starter tools or generator changes that change scaffolding output), not for CLI-only changes. The marker records provenance, not a checksum or ownership claim. The original and hardened development templates both used `v1`; neither can be identified reliably from that marker or from app-owned files. Do not infer or automatically migrate these installations.
- Discover projects and the resolved dependency graph through Cargo metadata. Preserve existing lock identities; stage a prospective manifest and lock in an isolated directory; edit TOML structurally. Reject configurations the isolated resolution cannot reproduce rather than silently upgrading or downgrading the project.
- Use `syn` to recognize the supported scaffold and tool router. Insert localized edits without reprinting handwritten code. Conflicting unmarked files or registrations require manual reconciliation. A marked installation is not regenerated.
- Compute the complete plan before writing. Journal both the original and planned content before applying, recheck before each write, persist per file, and recheck after compilation. On failure revert each unchanged installed path independently, leaving conflicting files and the journal for manual recovery. `--dry-run` shows the plan without applying it or building the project.

## Consequences

The journal is a manual recovery aid after interruption, not a filesystem transaction. Avoid concurrent editing; Cargo caches, build outputs and external effects of app code are outside the plan. Dry runs may populate Cargo's global cache. During verification, Cargo uses the application toolchain and executes normal app build scripts.

Keep the shape-specific code in the bootstrap and source transformations. A future official Laravel extension point can replace those edits without changing source ownership. Alternate workspaces, pre-integrated applications and layout migrations need their own compatibility work and tests.
