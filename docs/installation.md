# Installation and recovery

Use `cargo laravel-mcp init --dry-run` from a clean application working tree. It previews source, manifest, and lockfile changes without applying them or building the app. Cargo may still populate its cache. Initialization refuses resolutions that discard existing locked dependency identities.

Automatic installation targets the [supported standalone scaffold](../README.md#compatibility). Commit the generated files and `.laravel-mcp.toml` in your app; re-running `init` preserves customized source. Only run installation or `doctor` on apps you trust: Cargo can execute build scripts, and `doctor` also boots application providers.

## Installation identity

The canonical `0.1.0` baseline writes:

```toml
template_revision = "r1"
laravel_version = "0.3.0"
rmcp_version = "3.13.0"
```

The marker identifies the source baseline and supported dependencies, not the contents of the generated files. Keep it when customizing source. `doctor` checks the live dependency graph, integration, compilation, and application configuration. Unsupported markers are refused without changes to the app; review the integration manually.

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
