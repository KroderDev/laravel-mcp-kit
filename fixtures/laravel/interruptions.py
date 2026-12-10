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


if __name__ == "__main__":
    interrupt(Path(sys.argv[1]), sys.argv[2])
