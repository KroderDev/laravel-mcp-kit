#!/usr/bin/env bash
# Requires a built cargo-laravel-mcp on PATH. Use a disposable upstream clone.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
python3 "$here/prepare.py" "$work/app" "$@"
cd -- "$work/app"
cp Cargo.toml "$work/scaffold.toml"

assert_no_kit_license_notice() {
    local status=0
    grep -nE 'SPDX-License-Identifier:|LICENSE-MIT' "$@" || status=$?
    test "$status" -eq 1
}

assert_source_only() {
    test ! -e .laravel-mcp.toml && test ! -e .laravel-mcp-recovery
    test ! -e tests/mcp_smoke.rs && test ! -e tests/support/mcp_process.rs
    test ! -e src/mcp/LICENSE-MIT
    assert_no_kit_license_notice src/config/mcp.rs src/console/mcp.rs src/mcp/*.rs src/mcp/tools/*.rs
    python3 - "$work/scaffold.toml" <<'PY'
import sys
import tomllib

with open("Cargo.toml", "rb") as manifest:
    cargo = tomllib.load(manifest)
with open(sys.argv[1], "rb") as manifest:
    scaffold = tomllib.load(manifest)
assert set(cargo["dependencies"]["rmcp"]["features"]) == {
    "macros", "server", "transport-streamable-http-server",
}
assert cargo.get("dev-dependencies") == scaffold.get("dev-dependencies")
assert cargo["dependencies"].keys() - scaffold["dependencies"].keys() <= {
    "rmcp", "tokio", "tokio-util", "tracing",
}
PY
}

sdk_version() {
    python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["dependencies"]["rmcp"]["version"])'
}

enable_sdk_tests() {
    # The SDK HTTP client requires a Rustls provider even for the loopback test client.
    cargo add --dev --no-default-features "rmcp@$(sdk_version)" --features transport-streamable-http-client-reqwest
    cargo add --dev --no-default-features rustls@0.23 --features ring
}

check_runtime_dependency() {
    local sdk
    sdk=$(sdk_version)
    cp Cargo.toml "$work/runtime.toml"
    cp Cargo.lock "$work/runtime.lock"
    cargo remove --offline rmcp
    cargo add --offline --dev --no-default-features "rmcp@$sdk" --features macros,server,transport-streamable-http-server
    if cargo laravel-mcp doctor >"$work/dev-only" 2>&1; then
        exit 1
    fi
    grep -F 'missing direct runtime dependency: rmcp' "$work/dev-only"
    cargo remove --offline --dev rmcp
    cargo add --offline --no-default-features "rmcp@$sdk" --features macros,server
    if cargo laravel-mcp doctor >"$work/no-http" 2>&1; then
        exit 1
    fi
    grep -F 'enable the `transport-streamable-http-server` feature on rmcp' "$work/no-http"
    cp "$work/runtime.toml" Cargo.toml
    cp "$work/runtime.lock" Cargo.lock
}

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
    assert_source_only
    # Build with the installed production features and the scaffold tool off PATH.
    python3 - <<'PY'
import os
import shutil
import subprocess
from pathlib import Path

env = os.environ.copy()
# A second installation can share ~/.cargo/bin with rustup's shims.
sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
paths = [str(Path(sysroot) / "bin"), *os.get_exec_path()]
env["PATH"] = os.pathsep.join(p for p in paths if not shutil.which("cargo-laravel-mcp", path=p))
assert shutil.which("cargo-laravel-mcp", path=env["PATH"]) is None
subprocess.run(["cargo", "build", "--locked"], env=env, check=True)
subprocess.run(["cargo", "run", "--locked", "--", "mcp:serve", "--check"], env=env, check=True)
PY
    enable_sdk_tests
    mkdir -p tests/support
    cp "$here/mcp_smoke.rs" tests/mcp_smoke.rs
    cp "$here/mcp_process.rs" tests/support/mcp_process.rs
    cp "$here/../../skills/laravel-mcp-kit/scripts/smoke.py" tests/support/smoke.py
    cargo test --locked --test mcp_smoke
    exit 0
fi

python3 "$here/locked_dependencies.py"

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
assert_no_kit_license_notice "$work/dry-run"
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
assert_source_only
cargo laravel-mcp doctor >"$work/doctor"
grep -F 'OK: resolved Laravel Rust 0.3.0, rmcp 3.13.0' "$work/doctor"
if MCP_BIND=0.0.0.0:8081 MCP_ALLOW_REMOTE=true MCP_ALLOWED_HOSTS=localhost cargo laravel-mcp doctor >"$work/doctor" 2>&1; then
    exit 1
fi
grep -F 'requires application authentication enabled' "$work/doctor"
check_runtime_dependency

printf '\n// Edited by the application maintainer.\n' >>src/mcp/tools/example.rs
cp src/mcp/tools/example.rs "$work/example.before"
cargo laravel-mcp init >"$work/repeat"
grep -F 'No changes; existing source retained' "$work/repeat"
cmp src/mcp/tools/example.rs "$work/example.before"
assert_source_only
cargo laravel-mcp doctor >"$work/customized"
grep -F 'OK: application builds and MCP configuration is valid' "$work/customized"

python3 "$here/tool_registration.py"
enable_sdk_tests
bash "$here/add-probe.sh" "$work/app"

# A manually composed router need not follow the generator's naming or layout.
cp src/mcp/tools/mod.rs "$work/router.native"
cp src/mcp/tools/probe.rs "$work/probe.native"
python3 - <<'PY'
from pathlib import Path

for path in map(Path, ("src/mcp/tools/mod.rs", "src/mcp/tools/probe.rs")):
    path.write_text(path.read_text().replace("probe_routes", "application_routes"))
PY
cp src/mcp/tools/mod.rs "$work/router.manual"
cargo laravel-mcp doctor >"$work/manual-doctor"
grep -F 'OK: application builds and MCP configuration is valid' "$work/manual-doctor"
if cargo laravel-mcp add tool Sample >"$work/manual-add" 2>&1; then
    exit 1
fi
grep -F 'compose its routes manually' "$work/manual-add"
cmp src/mcp/tools/mod.rs "$work/router.manual"
test ! -e src/mcp/tools/sample.rs && test ! -e .laravel-mcp-recovery
cp "$work/router.native" src/mcp/tools/mod.rs
cp "$work/probe.native" src/mcp/tools/probe.rs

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
if FIXTURE_ROLLBACK_CONFLICT=chmod cargo laravel-mcp add tool Interrupted >"$work/mode-conflict" 2>&1; then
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

# A save interrupted in the middle of a UTF-8 character is still the user's
# edit. Preserve its exact bytes but remove the untouched generated file.
if FIXTURE_ROLLBACK_CONFLICT=partial-save cargo laravel-mcp add tool Interrupted >"$work/partial-save" 2>&1; then
    exit 1
fi
grep -F 'rollback incomplete; preserved conflicting files' "$work/partial-save"
printf '// caf\xc3' | cmp - src/mcp/tools/mod.rs
test ! -e src/mcp/tools/interrupted.rs
cmp "$work/router.clean" .laravel-mcp-recovery/before/src/mcp/tools/mod.rs
cp "$work/router.clean" src/mcp/tools/mod.rs
rm -rf .laravel-mcp-recovery

if [[ $EUID != 0 ]]; then
    # Lost access to the tools directory prevents safe rollback of either file.
    if FIXTURE_READ_ONLY=tools cargo laravel-mcp add tool Interrupted >"$work/inaccessible" 2>&1; then
        chmod u+rwx src/mcp/tools
        exit 1
    fi
    chmod u+rwx src/mcp/tools
    grep -F 'rollback incomplete; preserved conflicting files' "$work/inaccessible"
    grep -F 'inspecting src/mcp/tools/interrupted.rs' "$work/inaccessible"
    cmp "$work/router.clean" .laravel-mcp-recovery/before/src/mcp/tools/mod.rs
    cmp src/mcp/tools/mod.rs .laravel-mcp-recovery/after/src/mcp/tools/mod.rs
    cmp src/mcp/tools/interrupted.rs .laravel-mcp-recovery/after/src/mcp/tools/interrupted.rs
    cp "$work/router.clean" src/mcp/tools/mod.rs
    rm src/mcp/tools/interrupted.rs
    rm -rf .laravel-mcp-recovery

    # If only the root is read-only the source can be restored, but the
    # recovery record must stay active until manual review.
    if FIXTURE_READ_ONLY=root cargo laravel-mcp add tool Interrupted >"$work/read-only" 2>&1; then
        chmod u+w .
        exit 1
    fi
    chmod u+w .
    grep -F 'changes rolled back but could not retire' "$work/read-only"
    test ! -e src/mcp/tools/interrupted.rs
    cmp "$work/router.clean" src/mcp/tools/mod.rs
    test -f .laravel-mcp-recovery/RECOVER.txt
    cmp "$work/router.clean" .laravel-mcp-recovery/before/src/mcp/tools/mod.rs
    rm -rf .laravel-mcp-recovery

    # Once the journal has been retired, cleanup failure is only a warning.
    FIXTURE_READ_ONLY=journal cargo laravel-mcp add tool Archived >"$work/cleanup" 2>&1
    chmod u+w .laravel-mcp-finished-*/journal/after/src/mcp/tools
    grep -F 'could not remove inactive journal' "$work/cleanup"
    test ! -e .laravel-mcp-recovery
    test -f src/mcp/tools/archived.rs
    cmp src/mcp/tools/mod.rs .laravel-mcp-finished-*/journal/after/src/mcp/tools/mod.rs
    rm -rf .laravel-mcp-finished-*
fi
cp "$work/build.clean" build.rs

# Editors may preserve a BOM, which Rust accepts. Keep it and the original comment.
cp src/mcp/tools/mod.rs "$work/router.original"
{
    printf '\xef\xbb\xbf// Customized tool registry: café.\n'
    cat "$work/router.original"
} >src/mcp/tools/mod.rs
cargo laravel-mcp add tool GetProfile
assert_no_kit_license_notice src/mcp/tools/get_profile.rs
grep -Fx $'\xef\xbb\xbf// Customized tool registry: café.' src/mcp/tools/mod.rs
cp src/mcp/tools/get_profile.rs "$work/tool.before"
cp src/mcp/tools/mod.rs "$work/router.before"
if cargo laravel-mcp add tool GetProfile >"$work/duplicate" 2>&1; then
    exit 1
fi
grep -F 'already registered' "$work/duplicate"
if cargo laravel-mcp add tool Greet >"$work/duplicate-name" 2>&1; then
    exit 1
fi
grep -F 'already exists' "$work/duplicate-name"
if grep -F 'compose its routes manually' "$work/duplicate" "$work/duplicate-name"; then
    exit 1
fi
test ! -e src/mcp/tools/greet.rs
cmp src/mcp/tools/get_profile.rs "$work/tool.before"
cmp src/mcp/tools/mod.rs "$work/router.before"
test ! -e .laravel-mcp-recovery
test -z "$(compgen -G '.laravel-mcp-staging-*' -G '.laravel-mcp-finished-*' -G '.laravel-mcp-write-*')"
test -z "$(find src tests -name '.laravel-mcp-write-*')"
cargo test --locked --test mcp_context --test mcp_runtime
