# Installation and recovery

Use `cargo laravel-mcp init --dry-run` from a clean application working tree. The dry run shows changes to source, `Cargo.toml` and `Cargo.lock` without applying the plan or building the app. Cargo may still resolve/download crates into its cache. The kit stages manifest and lockfile edits separately and refuses resolutions that discard existing locked package identities. Resolve incompatible dependency constraints yourself before retrying.

The initial compatibility row covers one standalone official scaffold with a single binary. Custom bootstrap shapes, workspaces, `[patch]`/`[replace]`, path/git/alternate-registry dependencies and manually installed `rmcp` are outside automatic installation. Generated files and `.laravel-mcp.toml` belong in your application's version control. Re-running `init` does not replace customized source. The CLI formats new Rust files and makes localized edits to existing modules and the native tool router. Dynamic registrations that cannot be recognized statically still require compilation and review.

Keep other writers idle during installation. Compile verification runs `cargo check --locked --all-targets` and can execute Cargo build scripts; `doctor` also boots application providers. Only run these commands on applications you trust.

## Installation identity

A new `.laravel-mcp.toml` has the following fields:

```toml
schema_version = 1
template_revision = "r1"
installed_by = "0.1.0"
laravel_version = "0.3.0"
rmcp_version = "3.13.0"
```

`schema_version` identifies the marker format. `template_revision` identifies the embedded source baseline, independently of the CLI release recorded in `installed_by` (shown for the current CLI by `--version`). The dependency versions record the tested versions resolved at installation, not a claim about the current app. `doctor` reports the recorded revision, then checks the app's actual dependency graph and features against [`compatibility.toml`](../compatibility.toml), checks the integration shape, compiles, and checks application configuration. The marker does not certify that your files match the original templates. Keep it when customizing generated source.

Development markers with only `template = "v1"` are ambiguous: both the original and hardened source used that label. The CLI leaves those installs, unknown revisions, and unknown schemas untouched. Use a CLI that supports the recorded schema/revision if one exists. For legacy `v1`, review or maintain the integration manually, or initialize a clean scaffold and port your customizations deliberately. Do not stamp `r1` on a legacy installation just to make diagnostics pass.

## How writes are coordinated

`init`, `add`, `doctor`, and dry runs take the same exclusive, nonblocking project lock before Cargo inspects the manifest and hold it through verification and cleanup. Commands from the same standalone project, including its subdirectories, use the same lock. The OS releases it when the process exits. On Unix the lock is on the project directory; on other platforms the CLI can create a persistent `.laravel-mcp.lock` file even for a dry run. Do not remove or replace that file to release a lock.

The CLI prepares snapshots and instructions in a private staging directory and renames it to `.laravel-mcp-recovery/` before creating or replacing any planned app files. Each file is staged in its destination directory and published as a unit; a new file will not replace an existing one. Existing files retain their permissions. The CLI rechecks the live path immediately before publishing and after verification. On failure it rolls back in reverse order, restoring only paths that still match what it wrote at the rollback checkpoint (bytes, permissions, and Unix file identity). It continues rolling back other paths if one conflicts. On verified success or completed rollback, the CLI renames the journal out of the active location before deleting it. An interruption during that deletion does not leave an active journal.

This is not an atomic multi-file transaction or a power-loss durability guarantee. The lock coordinates kit processes using this protocol on a filesystem that supports the lock; older CLIs, editors, and Cargo do not participate. Path checks reject symlinks they observe, but another writer can still change paths between a check and a rename or removal. Ownership, ACLs, extended attributes, hard-link relationships, and changes that are undone between checks are not tracked. Cargo caches, build output, and side effects of app code are outside the plan.

## After a failed or interrupted write

All project commands stop if `.laravel-mcp-recovery/` exists. A leftover journal can contain a mix of original, applied, and already restored paths, including after an interrupted rollback. It can also be left after verification completed but before retirement. The journal records planned changes, not progress, and the CLI never automatically replays it.

1. Stop any outstanding kit command and its Cargo children, and pause other writers. Read `.laravel-mcp-recovery/RECOVER.txt` if present. If the instructions or snapshots are missing or unrecognized, preserve a copy of the entire journal and compare the app with version control or a trusted backup. Do not assume that no edits occurred, even if the journal is empty.
2. Compare each listed live path with `before/` (original bytes and permissions), `after/` (planned bytes), and your version control diff. Leave paths already restored alone. If you can attribute a change to the kit, restore the original contents and permissions from `before/`, or remove a solely kit-created file with no original. Matching bytes alone do not prove who wrote the file. Keep or merge divergent edits manually. Review any empty directories left behind before removing them.
3. Once every path is reconciled, move the journal out of the project or remove it. Run a fresh dry run before applying again.

An interruption can also leave `.laravel-mcp-staging-*` (unpublished snapshots), `.laravel-mcp-finished-*` (retired or empty cleanup directories), or `.laravel-mcp-write-*` (temporary replacements in a destination directory). These do not block commands. Once the processes have stopped and the app and any active journal have been reviewed, you can remove these scratch paths. Keep lock, journal, and scratch files out of commits.
