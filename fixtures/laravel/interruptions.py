"""Pause the real CLI at a child-process boundary before sending SIGKILL."""

import os
from pathlib import Path
import signal
import subprocess
import sys
import time


def interrupt(work, phase):
    ready = work / f"{phase}.ready"
    env = {**os.environ, "FIXTURE_INTERRUPT_MARKER": str(ready)}
    journal = Path(".laravel-mcp-recovery")
    if phase == "planning":
        cargo = work / "pause-cargo"
        cargo.write_text('#!/bin/sh\ntouch "$FIXTURE_INTERRUPT_MARKER"\nexec sleep 300\n')
        cargo.chmod(0o700)
        env["CARGO"] = str(cargo)
        args = ["init"]
    else:
        args = ["add", "tool", "Interrupted"]

    # Run the Cargo subcommand binary directly so Cargo does not override CARGO.
    with subprocess.Popen(
        ["cargo-laravel-mcp", *args], env=env, start_new_session=True,
    ) as installer:
        try:
            deadline = time.monotonic() + 90
            while not ready.exists() and installer.poll() is None and time.monotonic() < deadline:
                time.sleep(0.05)
            assert ready.exists() and installer.poll() is None, f"never reached {phase}"
            if phase == "verify":
                assert (journal / "RECOVER.txt").is_file()
            else:
                assert not journal.exists()
            competitor = subprocess.run(
                ["cargo-laravel-mcp", "init", "--dry-run"], cwd="src",
                capture_output=True, text=True, timeout=5,
            )
            assert competitor.returncode != 0, competitor.stdout
            assert "another Laravel MCP Kit command is running" in competitor.stderr, competitor.stderr
        finally:
            try:
                os.killpg(installer.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        assert installer.wait(timeout=5) == -signal.SIGKILL


def edit_during_resolution(work):
    # Save an editor change while Cargo resolves in the sandbox. The installer
    # must abandon the stale plan before publishing the journal or any source.
    source = Path("src/lib.rs")
    original = source.read_bytes()
    manifest = Path("Cargo.toml").read_bytes()
    cargo = work / "edit-and-resolve"
    cargo.write_text('''#!/bin/sh
for arg in "$@"; do
    if [ "$arg" = --manifest-path ] && ! [ -e "$FIXTURE_EDITED" ]; then
        printf '// saved by editor\\n' >> src/lib.rs
        touch "$FIXTURE_EDITED"
    fi
done
exec cargo "$@"
''')
    cargo.chmod(0o700)
    env = {**os.environ, "CARGO": str(cargo), "FIXTURE_EDITED": str(work / "edited")}
    try:
        result = subprocess.run(
            ["cargo-laravel-mcp", "init"], env=env, capture_output=True, text=True,
        )
        assert result.returncode and "src/lib.rs changed since planning" in result.stderr, result.stderr
        assert source.read_bytes() == original + b"// saved by editor\n"
        assert Path("Cargo.toml").read_bytes() == manifest
        assert not Path("Cargo.lock").exists()
        assert not Path("src/mcp").exists()
        assert not Path(".laravel-mcp-recovery").exists()
        assert not list(Path.cwd().glob(".laravel-mcp-staging-*"))
    finally:
        source.write_bytes(original)


if __name__ == "__main__":
    interrupt(Path(sys.argv[1]), sys.argv[2])
    if sys.argv[2] == "planning":
        edit_during_resolution(Path(sys.argv[1]))
