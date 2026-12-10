#!/usr/bin/env bash
# Requires a built cargo-laravel-mcp on PATH. Use a disposable upstream clone.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
python3 "$here/prepare.py" "$work/app" "$@"
cd -- "$work/app"
if [[ "${1:-}" == --stock ]]; then
    cp Cargo.lock "$work/lock.before"
    cargo laravel-mcp init
    python3 - "$work/lock.before" Cargo.lock <<'PY'
import sys
import tomllib

def locked(path):
    with open(path, "rb") as manifest:
        return {(p["name"], p["version"], p["source"], p.get("checksum"))
                for p in tomllib.load(manifest)["package"] if "source" in p}

removed = locked(sys.argv[1]) - locked(sys.argv[2])
assert not removed, removed
PY
    cargo test --locked --test mcp_smoke
    exit 0
fi

# Stop the command before Cargo metadata returns: no journal or scaffold edits.
before=$(git status --porcelain --untracked-files=all)
python3 "$here/interruptions.py" "$work" planning
test ! -e .laravel-mcp-recovery
test "$(git status --porcelain --untracked-files=all)" = "$before"

# Fail mid-apply, after the earlier module edits, without reaching verification.
if [[ $EUID != 0 ]]; then
    mkdir src/mcp
    chmod 500 src/mcp
    cp -p src/lib.rs "$work/lib.initial"
    chmod 751 src/lib.rs
    before=$(git status --porcelain --untracked-files=all)
    if cargo laravel-mcp init >"$work/apply-failure" 2>&1; then
        exit 1
    fi
    chmod 700 src/mcp
    rmdir src/mcp
    grep -F 'changes rolled back' "$work/apply-failure"
    grep -F '/src/mcp/mod.rs' "$work/apply-failure"
    grep -F 'Permission denied' "$work/apply-failure"
    test "$(git status --porcelain --untracked-files=all)" = "$before"
    cmp src/lib.rs "$work/lib.initial"
    python3 -c 'from pathlib import Path; assert Path("src/lib.rs").stat().st_mode & 0o777 == 0o751'
    cp -p "$work/lib.initial" src/lib.rs
fi
# A valid Rust edit that fails compilation should not prevent planning or survive rollback
# as anything other than the original user-owned file.
cp src/lib.rs "$work/lib.clean"
printf '\ncompile_error!("fixture rollback probe");\n' >>src/lib.rs
cp src/lib.rs "$work/lib.before"
cp Cargo.toml "$work/manifest.before"
before=$(git status --porcelain --untracked-files=all)

cargo laravel-mcp init --dry-run >"$work/dry-run"
grep -Fx -- '+++ b/Cargo.toml' "$work/dry-run"
grep -Fx -- '+++ b/src/mcp/server.rs' "$work/dry-run"
grep -Fx -- '+++ b/src/mcp/LICENSE-MIT' "$work/dry-run"
test "$(git status --porcelain --untracked-files=all)" = "$before"
cmp Cargo.toml "$work/manifest.before"
test ! -e Cargo.lock && test ! -e .laravel-mcp.toml

if cargo laravel-mcp init >"$work/rollback" 2>&1; then
    exit 1
fi
grep -F 'fixture rollback probe' "$work/rollback"
grep -F 'changes rolled back' "$work/rollback"
test "$(git status --porcelain --untracked-files=all)" = "$before"
cmp Cargo.toml "$work/manifest.before"
cmp src/lib.rs "$work/lib.before"
test ! -e Cargo.lock && test ! -e .laravel-mcp.toml && test ! -e .laravel-mcp-recovery
cp "$work/lib.clean" src/lib.rs

cargo laravel-mcp init
grep -F 'Permission is hereby granted' src/mcp/LICENSE-MIT
cli_version=$(cargo laravel-mcp --version)
python3 - "$cli_version" <<'PY'
import sys
import tomllib

with open(".laravel-mcp.toml", "rb") as marker:
    assert tomllib.load(marker) == dict(
        schema_version=1, template_revision="r1", installed_by=sys.argv[1].split()[-1],
        laravel_version="0.3.0", rmcp_version="3.13.0",
    )
PY
cp .laravel-mcp.toml "$work/marker.before"
cargo laravel-mcp doctor >"$work/doctor"
grep -F 'Recorded template revision r1' "$work/doctor"
if MCP_BIND=0.0.0.0:8081 MCP_ALLOW_REMOTE=true MCP_ALLOWED_HOSTS=localhost cargo laravel-mcp doctor >"$work/doctor" 2>&1; then
    exit 1
fi
grep -F 'requires application authentication enabled' "$work/doctor"

printf '\n// Edited by the application maintainer.\n' >>src/mcp/tools/example.rs
cp src/mcp/tools/example.rs "$work/example.before"
cargo laravel-mcp init >"$work/repeat"
grep -F 'No changes; existing source retained' "$work/repeat"
cmp src/mcp/tools/example.rs "$work/example.before"
cmp .laravel-mcp.toml "$work/marker.before"
cargo laravel-mcp doctor >"$work/customized"
grep -F 'source may be customized' "$work/customized"
grep -F 'OK: resolved Laravel Rust 0.3.0, rmcp 3.13.0' "$work/customized"

bash "$here/add-probe.sh" "$work/app"
cp build.rs "$work/build.clean"
cp src/mcp/tools/mod.rs "$work/router.clean"
cp "$here/concurrent_edit.rs" build.rs
printf 'unrelated app content\n' >src/mcp/tools/unrelated.txt
cp src/mcp/tools/unrelated.txt "$work/unrelated.before"

# Kill the installer once the build script confirms verification has started.
python3 "$here/interruptions.py" "$work" verify
test -f .laravel-mcp-recovery/RECOVER.txt
cmp "$work/router.clean" .laravel-mcp-recovery/before/src/mcp/tools/mod.rs
cmp src/mcp/tools/mod.rs .laravel-mcp-recovery/after/src/mcp/tools/mod.rs
cmp src/mcp/tools/interrupted.rs .laravel-mcp-recovery/after/src/mcp/tools/interrupted.rs
if cargo laravel-mcp add tool Interrupted >"$work/interrupted" 2>&1; then
    exit 1
fi
grep -F 'review RECOVER.txt before retrying' "$work/interrupted"
# Stop after one manual recovery step; re-running commands must not replay the rest.
rm src/mcp/tools/interrupted.rs
if cargo laravel-mcp doctor >"$work/partial-recovery" 2>&1; then
    exit 1
fi
grep -F 'review RECOVER.txt before retrying' "$work/partial-recovery"
cmp src/mcp/tools/mod.rs .laravel-mcp-recovery/after/src/mcp/tools/mod.rs
test ! -e src/mcp/tools/interrupted.rs
cp -p .laravel-mcp-recovery/before/src/mcp/tools/mod.rs src/mcp/tools/mod.rs
rm -rf .laravel-mcp-recovery

# Simulate an edit during successful compilation. Roll back other paths, retain
# the new edit and leave snapshots that explain how to recover.
if cargo laravel-mcp add tool Interrupted >"$work/conflict" 2>&1; then
    exit 1
fi
grep -F 'rollback incomplete; preserved conflicting files' "$work/conflict"
test ! -e src/mcp/tools/interrupted.rs
test -f .laravel-mcp-recovery/RECOVER.txt
cmp "$work/router.clean" .laravel-mcp-recovery/before/src/mcp/tools/mod.rs
cp .laravel-mcp-recovery/after/src/mcp/tools/mod.rs "$work/router.edited"
printf '\n// Concurrent fixture edit.\n' >>"$work/router.edited"
cmp "$work/router.edited" src/mcp/tools/mod.rs
if cargo laravel-mcp add tool Interrupted >"$work/retry" 2>&1; then
    exit 1
fi
grep -F 'review RECOVER.txt before retrying' "$work/retry"
cp "$work/router.clean" src/mcp/tools/mod.rs
rm -rf .laravel-mcp-recovery

# A failed compile also uses conflict-aware rollback: even with unchanged bytes,
# don't remove a new file whose permissions were edited by someone else.
if FIXTURE_ROLLBACK_CONFLICT=1 cargo laravel-mcp add tool Interrupted >"$work/mode-conflict" 2>&1; then
    exit 1
fi
grep -F 'fixture verification failure after chmod' "$work/mode-conflict"
grep -F 'rollback incomplete; preserved conflicting files' "$work/mode-conflict"
cmp src/mcp/tools/interrupted.rs .laravel-mcp-recovery/after/src/mcp/tools/interrupted.rs
cmp "$work/router.clean" src/mcp/tools/mod.rs
python3 -c 'from pathlib import Path; assert Path("src/mcp/tools/interrupted.rs").stat().st_mode & 0o777 == 0o644'
cmp "$work/unrelated.before" src/mcp/tools/unrelated.txt
rm src/mcp/tools/interrupted.rs
rm -rf .laravel-mcp-recovery
cp "$work/build.clean" build.rs

# Editors may preserve a BOM, which Rust accepts. Keep it and the original comment.
cp src/mcp/tools/mod.rs "$work/router.original"
{
    printf '\xef\xbb\xbf// Customized tool registry: café.\n'
    cat "$work/router.original"
} >src/mcp/tools/mod.rs
cargo laravel-mcp add tool GetProfile
grep -Fx $'\xef\xbb\xbf// Customized tool registry: café.' src/mcp/tools/mod.rs
cp src/mcp/tools/get_profile.rs "$work/tool.before"
cp src/mcp/tools/mod.rs "$work/router.before"
if cargo laravel-mcp add tool GetProfile >"$work/duplicate" 2>&1; then
    exit 1
fi
grep -F 'already registered' "$work/duplicate"
cmp src/mcp/tools/get_profile.rs "$work/tool.before"
cmp src/mcp/tools/mod.rs "$work/router.before"
test ! -e .laravel-mcp-recovery
test -z "$(compgen -G '.laravel-mcp-staging-*' -G '.laravel-mcp-finished-*' -G '.laravel-mcp-write-*')"
test -z "$(find src tests -name '.laravel-mcp-write-*')"
cargo test --locked --test mcp_context --test mcp_runtime
