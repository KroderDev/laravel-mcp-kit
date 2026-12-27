# Installation and recovery

Use `cargo laravel-mcp init --dry-run` from a clean application working tree. It previews source, manifest, and lockfile changes without applying them or building the app. Cargo may still populate its cache. Initialization refuses resolutions that discard existing locked dependency identities.

Automatic installation targets the [supported standalone scaffold](../README.md#compatibility). Commit the generated application source and Cargo changes. The kit's [generated-code exception](../README.md#verification-and-licensing) does not require you to include the kit's MIT notice. You can uninstall the CLI as soon as you finish. Only run these commands on apps you trust: Cargo can execute build scripts, and `doctor` also boots application providers.

## Recognizing an integration

- `init` checks for an `rmcp` dependency and a literal `mcp:serve` Laravel command registration under `src/`. With both present and Streamable HTTP enabled in the locked graph, it leaves the project untouched. Partial or conflicting evidence is an error. With neither, it checks the scaffold and refuses existing modules or files that would collide with the new source.
- `doctor` reports the actual resolved versions and checks the transport feature, production and test-target compilation, and `mcp:serve --check`. A manual integration can use different modules, bootstrap code, router composition, or dependency versions. Its check mode must validate settings and exit without binding. The kit's own fixtures exercise wire behavior; `doctor` does not start a listening server or test tools.
- `add tool` accepts ASCII letters, digits and underscores starting with a letter. The input and its snake_case form must each fit in 64 characters. Choose a usable Rust 2024 identifier other than `lib` or `mod`. If a module or tool already exists, edit it or choose a distinct name.
- Automatic registration requires a recognizable composition in `src/mcp/tools/mod.rs`: unconditional external modules under `src/mcp`, a `Server` wired to `tools::router()`, and a sum of native `Server::<module>_routes()` calls. If the shape differs, add the `#[tool]` and compose its `#[tool_router]` routes manually. No registration outside normal Rust and rmcp is required.

The CLI works on standalone apps with the `app` library and one binary at the usual scaffold paths. Source inspection is not Rust name resolution or macro expansion. For example, a renamed command attribute or generated registration may not be recognized; when that happens, work directly in the application. Dependency information stays in Cargo: the manifest declares requirements, the lockfile records the resolution, and `cargo metadata --locked` reports the graph and features.

## How writes are coordinated

Commands take the same exclusive project-directory lock before Cargo discovery, even when run from a subdirectory. The OS releases it on exit. The lock requires Unix and is verified on Linux.

Before editing the app, the CLI publishes a complete `.laravel-mcp-recovery/` journal. Files are replaced atomically one at a time, retaining existing permissions; new files never overwrite existing ones. Rollback checks bytes, permissions, and file identity. It preserves divergent paths, restores unaffected paths, and keeps the active journal if rollback is incomplete. After success or full rollback, the CLI moves the journal out of the active location before deleting it.

Pause other writers: they do not take the lock and can race between a check and a write. This is not a multi-file atomic transaction or a power-loss guarantee. Cargo caches, build effects, and metadata beyond basic permissions are outside rollback.

## After a failed or interrupted write

All project commands stop while `.laravel-mcp-recovery/` exists. The journal records planned changes, not which writes ran or which have been rolled back. Recovery is manual.

1. Stop any outstanding kit command and its Cargo children, then read `.laravel-mcp-recovery/RECOVER.txt`. If instructions or snapshots are missing, keep the journal and compare the app with version control or a trusted backup. An empty journal does not prove that nothing changed.
2. Compare each live path with `before/` (original bytes and permissions), `after/` (planned bytes), and your diff. Restore or remove only changes you can attribute to the kit. Leave restored paths alone and keep or merge divergent edits manually.
3. Once reconciled, move or remove the journal and run a fresh dry run before retrying.

After stopping the processes and reviewing the app and journal, remove any leftover `.laravel-mcp-staging-*`, `.laravel-mcp-finished-*`, or `.laravel-mcp-write-*` scratch paths. Keep these and the recovery journal out of commits.
