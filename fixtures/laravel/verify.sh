#!/usr/bin/env bash
# Requires a built cargo-laravel-mcp on PATH. Use a disposable upstream clone.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
python3 "$here/prepare.py" "$work/app" "$@"
cd -- "$work/app"
if [[ "${1:-}" == --stock ]]; then
    cargo laravel-mcp init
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
cargo laravel-mcp doctor
if MCP_BIND=0.0.0.0:8081 cargo laravel-mcp doctor >"$work/doctor" 2>&1; then
    exit 1
fi
grep -F 'MCP_BIND must be loopback' "$work/doctor"

printf '\n// Edited by the application maintainer.\n' >>src/mcp/tools/example.rs
cp src/mcp/tools/example.rs "$work/example.before"
cargo laravel-mcp init >"$work/repeat"
grep -F 'No changes; existing source retained' "$work/repeat"
cmp src/mcp/tools/example.rs "$work/example.before"

bash "$here/add-probe.sh" "$work/app"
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
cargo test --locked --test mcp_smoke --test mcp_context
