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

# Kill the installer once the build script confirms verification has started.
python3 - "$work/interruption.ready" <<'PY'
import os
from pathlib import Path
import signal
import subprocess
import sys
import time

marker = Path(sys.argv[1])
with subprocess.Popen(
    ["cargo", "laravel-mcp", "add", "tool", "Interrupted"],
    env={**os.environ, "FIXTURE_INTERRUPT_MARKER": str(marker)},
    start_new_session=True,
) as installer:
    try:
        deadline = time.monotonic() + 90
        while not marker.exists() and installer.poll() is None and time.monotonic() < deadline:
            time.sleep(0.05)
        assert marker.exists() and installer.poll() is None, "installer never reached verification"
    finally:
        try:
            os.killpg(installer.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    assert installer.wait(timeout=5) == -signal.SIGKILL
PY
test -f .laravel-mcp-recovery/RECOVER.txt
cmp "$work/router.clean" .laravel-mcp-recovery/before/src/mcp/tools/mod.rs
cmp src/mcp/tools/mod.rs .laravel-mcp-recovery/after/src/mcp/tools/mod.rs
cmp src/mcp/tools/interrupted.rs .laravel-mcp-recovery/after/src/mcp/tools/interrupted.rs
if cargo laravel-mcp add tool Interrupted >"$work/interrupted" 2>&1; then
    exit 1
fi
grep -F 'review RECOVER.txt before retrying' "$work/interrupted"
cp .laravel-mcp-recovery/before/src/mcp/tools/mod.rs src/mcp/tools/mod.rs
rm src/mcp/tools/interrupted.rs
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
cp "$work/build.clean" build.rs
rm -rf .laravel-mcp-recovery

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
cargo test --locked --test mcp_context --test mcp_runtime
