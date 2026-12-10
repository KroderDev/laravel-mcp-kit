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

For ordinary CLI dependency updates, use `cargo update` and review the `Cargo.lock` diff. For generated-app compatibility changes, edit [`compatibility.toml`](compatibility.toml), verify both fixture variants, and record any new API assumptions in an ADR. A dependency resolution alone does not qualify a new row. Keep template changes reviewable; customized app code is not automatically upgraded.

## Dependency and code scanning

[Dependabot](.github/dependabot.yml) checks Cargo and GitHub Actions weekly. Minor and patch updates are grouped per ecosystem; major updates get separate PRs. The generated-app pins in `compatibility.toml` are reviewed separately.

[Dependency Review](.github/workflows/dependency-review.yml) uses GitHub's dependency graph and fails on new high or critical vulnerabilities in PRs to `main`. Its `Review dependencies` check is required before merging. [CodeQL](.github/workflows/codeql.yml) scans the repository's Rust, Python, and GitHub Actions code on PRs to `main`, pushes to `main`, and weekly.

## Licensing and releases

Contributions to this project and the original templates are accepted under the [MIT license](LICENSE). Verify provenance and redistribution terms before bringing in external code. Use [Conventional Commits](https://www.conventionalcommits.org/) so Release Please can generate release notes and update the Cargo versions. Do not edit `CHANGELOG.md` manually.

Maintainers run [Release Please](.github/workflows/release-please.yml) on `main` with `create_release` unchecked to open or refresh the release PR. Verify its exact candidate against the [release gate](docs/release-review.md#release-gate). Once approved and merged, rerun with `create_release` checked to create the tag and GitHub release. The workflow never publishes to crates.io.

Before the first dispatch, configure a repository-scoped `RELEASE_PLEASE_TOKEN` with access to contents, issues and pull requests if needed to allow PR creation or trigger the required checks. The built-in token fallback requires the repository to allow Actions to create PRs and may not trigger CI automatically. Check that CI ran before merging the release PR.
