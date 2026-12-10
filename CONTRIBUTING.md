# Contributing

[`rust-toolchain.toml`](rust-toolchain.toml) pins the verified Rust toolchain with `rustfmt` and `clippy`. The generated-app checks also need Git, Bash, and Python 3.11 or newer. Tests fetch crates from crates.io and the official Laravel scaffold from GitHub. For the shell fixture, export the same active `RUSTUP_TOOLCHAIN` before it enters the scaffold directory.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo package --list
cargo package --locked
cargo build --locked
export RUSTUP_TOOLCHAIN="$(rustup show active-toolchain | cut -d ' ' -f 1)"
PATH="$PWD/target/debug:$PATH" bash fixtures/laravel/verify.sh
```

Start with a failing test at the CLI or SDK boundary, make the smallest change that passes it, then refactor. Keep fixtures independent of databases, queues, and hosted services other than the explicit in-memory SQLite fixture. Run the stock scaffold check too when changing Cargo dependencies or bootstrap assumptions:

```sh
PATH="$PWD/target/debug:$PATH" bash fixtures/laravel/verify.sh --stock
```

For ordinary CLI dependency updates, use `cargo update` and review the `Cargo.lock` diff. For generated-app compatibility changes, edit [`compatibility.toml`](compatibility.toml), verify both fixture variants, and record any new API assumptions in an ADR. Keep template changes reviewable; the CLI does not rewrite customized app code to match its templates.

## Dependency and code scanning

[Dependabot](.github/dependabot.yml) checks Cargo and GitHub Actions weekly. Minor and patch updates are grouped per ecosystem; major updates get separate PRs. The generated-app pins in `compatibility.toml` are reviewed separately.

[Dependency Review](.github/workflows/dependency-review.yml) uses GitHub's dependency graph and fails on new high or critical vulnerabilities in PRs to `main`. Its `Review dependencies` check is required before merging. [CodeQL](.github/workflows/codeql.yml) scans the repository's Rust, Python, and GitHub Actions code on PRs to `main`, pushes to `main`, and weekly.

## Licensing and releases

Contributions are accepted under the [MIT license](LICENSE). Contributions to templates must also grant the [generated-code exception](README.md#verification-and-licensing). Verify provenance and redistribution terms before bringing in external code.

Use [Conventional Commits](https://www.conventionalcommits.org/) so Release Please can generate release notes and update the Cargo versions. Do not edit `CHANGELOG.md` manually.

On pushes to `main`, [Release Please](.github/workflows/release-please.yml) opens or refreshes the release PR. Verify the candidate against the [release gate](docs/release-review.md#release-gate) before merging it. Merging the release PR triggers the same workflow, which creates the `vX.Y.Z` tag and GitHub Release and calls [Publish crate](.github/workflows/publish.yml) to attach the `.crate` archive and publish `cargo-laravel-mcp` to crates.io from the tagged commit.

If the publish job fails, fix the cause and re-run the failed job from the original workflow run. Use **Run workflow** on `main` only if Release Please needs to catch up on a missed push.

In **Settings → Secrets and variables → Actions**, configure:

- `RELEASE_PLEASE_TOKEN`: a repository-scoped GitHub token with write access to contents, issues and pull requests so the release PR triggers CI. The built-in token fallback requires the repository to allow Actions to create PRs and may not trigger CI automatically. Check that CI ran before merging the release PR.
- `CARGO_REGISTRY_TOKEN`: a [crates.io API token](https://crates.io/settings/tokens) from an account with a verified email, scoped to `cargo-laravel-mcp`, with `publish-new` for the first release and `publish-update` for subsequent releases. The Release Please workflow checks that this secret is set before it runs the action.
