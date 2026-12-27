"""Exercise `add tool` against an initialized, application-edited scaffold."""

from contextlib import contextmanager
from pathlib import Path
import subprocess


tools = Path("src/mcp/tools")
router = tools / "mod.rs"
example = tools / "example.rs"


@contextmanager
def edit(path, old, new):
    source = path.read_text()
    assert source.count(old) == 1, (path, old)
    path.write_text(source.replace(old, new))
    try:
        yield
    finally:
        path.write_text(source)


def sources():
    return {p: p.read_bytes() for p in Path("src").rglob("*.rs")}


def expect_refusal(reason):
    before = sources()
    result = subprocess.run(
        ["cargo", "laravel-mcp", "add", "tool", "GetProfile"],
        capture_output=True, text=True,
    )
    assert result.returncode and reason in result.stderr, result.stderr
    assert sources() == before, reason
    assert not Path(".laravel-mcp-recovery").exists()


# The public MCP name can differ from both the module and the Rust method.
with edit(example, '#[tool(description',
          '#[rmcp::tool(annotations(read_only_hint = true), name = "get_profile", description'):
    expect_refusal("an rmcp tool named `get_profile` already exists")

with edit(example, "impl Server {", '''impl Server {
    #[tool(name = "greet")]
    fn another_greeting(&self) -> String { "Hi".into() }
'''):
    expect_refusal("duplicate rmcp tool name `greet`")

# Never choose between two sources for one module, or adopt unregistered user code.
for module, reason in [
    ("example", "expected exactly one source file"),
    ("get_profile", "existing tool implementation for get_profile"),
]:
    nested = tools / module / "mod.rs"
    nested.parent.mkdir()
    nested.write_text("// Application-owned module\n")
    try:
        expect_refusal(reason)
    finally:
        nested.unlink()
        nested.parent.rmdir()

# An edit must reach the live router unconditionally, or be left to the author.
flat_router = router.rename(tools.with_suffix(".rs"))
try:
    expect_refusal("compose its routes manually")
finally:
    flat_router.rename(router)

for path, old, custom in [
    (tools.parent / "mod.rs", "mod tools;", '#[path = "tools/mod.rs"] mod tools;'),
    (tools.parent / "server.rs", "tools::router()", "(tools::router)()"),
    (router, "mod example;", "#[cfg(unix)] mod example;"),
    (router, "pub(super) fn router", "#[cfg(unix)] pub(super) fn router"),
    (router, "Server::example_routes()", "let routes = Server::example_routes(); routes"),
    (router, "Server::example_routes()", "Server::example_routes().clone()"),
    (router, "Server::example_routes()", "(Server::example_routes)()"),
    (router, "Server::example_routes()", "Server::example_routes() + Server::example_routes()"),
]:
    with edit(path, old, custom):
        expect_refusal("compose its routes manually")

# The application removed the example. Register its first real tool while
# preserving the trailing comment and the editor's CRLF line endings.
original = router.read_bytes()
try:
    empty = router.read_text().replace("mod example;", "").replace(
        "Server::example_routes()", "ToolRouter::new() // public tools"
    )
    router.write_bytes(empty.replace("\n", "\r\n").encode())
    subprocess.run(["cargo", "laravel-mcp", "add", "tool", "GetProfile"], check=True)
    registered = router.read_bytes()
    assert b"Server::get_profile_routes() // public tools\r\n" in registered
    assert b"mod get_profile;\r\n" in registered
    assert (tools / "get_profile.rs").is_file()
finally:
    router.write_bytes(original)
    (tools / "get_profile.rs").unlink(missing_ok=True)
