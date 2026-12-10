// This runs during cargo check after the CLI has installed its plan. The
// comment is a valid Rust edit, so compilation succeeds and verification must
// notice the conflict independently of Cargo's exit status.
fn main() -> std::io::Result<()> {
    use std::{fs::OpenOptions, io::Write};
    println!("cargo:rerun-if-env-changed=FIXTURE_INTERRUPT_MARKER");
    if let Some(marker) = std::env::var_os("FIXTURE_INTERRUPT_MARKER") {
        std::fs::write(marker, b"verification started")?;
        loop {
            std::thread::park();
        }
    }
    OpenOptions::new()
        .append(true)
        .open("src/mcp/tools/mod.rs")?
        .write_all(b"\n// Concurrent fixture edit.\n")
}
