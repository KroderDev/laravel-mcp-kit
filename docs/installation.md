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

## After a failed or interrupted write

The CLI attempts to roll back changes still matching its planned output, leaving divergent files untouched. If a run is interrupted or rollback cannot finish, commands that write will refuse to continue while `.laravel-mcp-recovery/` exists:

1. Stop any outstanding kit command and read `RECOVER.txt`. If the journal was interrupted before that file was written, the kit had not started applying project edits.
2. Compare each listed live path to `before/` and `after/` in the journal and to your version control diff. Restore a file matching `after/` from `before/`; if there was no original, remove the planned new file. Leave already restored paths alone. Merge or retain divergent files manually.
3. Remove `.laravel-mcp-recovery/` only once reconciled. Run a fresh dry run before applying again.

The plan is not an atomic multi-file filesystem transaction. It detects content changes at checkpoints, not all races with simultaneous writers. Cargo caches, build output, and other side effects of app code are not rolled back. Keep the recovery directory out of commits.
