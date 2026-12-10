"""Fetch the pinned official scaffold and prepare a disposable test application."""

import argparse
import re
import subprocess
import tomllib
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--stock", action="store_true")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    with (root / "compatibility.toml").open("rb") as matrix:
        tested = tomllib.load(matrix)

    destination = args.destination.resolve()
    destination.mkdir()  # Require a fresh directory.
    subprocess.run(["git", "init", "--quiet"], cwd=destination, check=True)
    subprocess.run(
        [
            "git", "fetch", "--quiet", "--depth=1",
            "https://github.com/laravel/rust", tested["scaffold-revision"],
        ],
        cwd=destination,
        check=True,
    )
    subprocess.run(
        ["git", "checkout", "--quiet", "--detach", tested["scaffold-revision"]],
        cwd=destination,
        check=True,
    )

    if args.stock:
        # Keep the upstream manifest unchanged even when a newer Laravel release exists.
        subprocess.run(
            ["cargo", "update", "-p", "laravel-rust", "--precise", tested["laravel"]],
            cwd=destination,
            check=True,
        )
    else:
        # The SQLite variant starts without a lockfile to exercise init's first resolution.
        manifest = destination / "Cargo.toml"
        laravel = tested["laravel"]
        updated, count = re.subn(
            r'^laravel-rust\s*=\s*\{\s*version\s*=\s*"[^"\n]+",'
            r'\s*features\s*=\s*\[[^\]\n]*\]\s*\}$',
            f'laravel-rust = {{ version = "={laravel}", features = ["database-sqlite"] }}',
            manifest.read_text(encoding="utf-8"),
            flags=re.MULTILINE,
        )
        if count != 1:
            raise SystemExit("upstream Laravel dependency declaration changed; update the SQLite fixture")
        # HTTP-level assertions need status codes and deliberately dropped bodies.
        if "[dev-dependencies]" in updated:
            raise SystemExit("upstream added a dev-dependencies table; update the SQLite fixture")
        updated += '\n[dev-dependencies]\nreqwest = { version = "0.13", default-features = false }\n'
        manifest.write_text(updated, encoding="utf-8")


if __name__ == "__main__":
    main()
