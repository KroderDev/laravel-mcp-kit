"""Check that init protects an application's existing Cargo resolution."""

from pathlib import Path
import subprocess


manifest = Path("Cargo.toml")
lock = Path("Cargo.lock")
original = manifest.read_text()
assert not lock.exists()


def expect_refusal(declarations, reason, pin=None):
    manifest.write_text(declarations)
    try:
        if pin:
            package, version = pin
            subprocess.run(["cargo", "update", "-q", "-p", package, "--precise", version], check=True)
        else:
            subprocess.run(["cargo", "generate-lockfile", "-q"], check=True)
        locked = lock.read_bytes()
        result = subprocess.run(["cargo", "laravel-mcp", "init"], capture_output=True, text=True)
        assert result.returncode and reason in result.stderr, result.stderr
        assert lock.read_bytes() == locked
        assert manifest.read_text() == declarations
        assert not Path("src/mcp").exists()
        assert not Path(".laravel-mcp-recovery").exists()
    finally:
        manifest.write_text(original)
        lock.unlink(missing_ok=True)


# A requirement admitting the supported release doesn't mean the app runs it.
expect_refusal(
    original.replace('"=0.3.0"', '">=0.2, <0.4"'),
    "unsupported resolved laravel-rust 0.2.0", pin=("laravel-rust", "0.2.0"),
)

# A project migrating across two releases must choose which one runs the command.
expect_refusal(
    original.replace(
        "[dependencies]",
        '[dependencies]\nlegacy = { package = "laravel-rust", version = "=0.2.0", default-features = false }',
    ),
    "multiple direct runtime dependencies on laravel-rust",
)

# The SDK needs sse-stream >=0.2.4. Even a compatible patch upgrade to an
# existing application dependency needs the maintainer's explicit approval.
expect_refusal(
    original.replace("[dependencies]", '[dependencies]\nsse-stream = "0.2"'),
    "remove or change locked dependency sse-stream 0.2.3", pin=("sse-stream", "0.2.3"),
)
