// This runs during cargo check after the CLI has installed its plan. The
// comment is a valid Rust edit, so compilation succeeds and verification must
// notice the conflict independently of Cargo's exit status.
fn main() -> std::io::Result<()> {
    use std::{fs::OpenOptions, io::Write};
    println!("cargo:rerun-if-env-changed=FIXTURE_INTERRUPT_MARKER");
    println!("cargo:rerun-if-env-changed=FIXTURE_ROLLBACK_CONFLICT");
    if let Some(marker) = std::env::var_os("FIXTURE_INTERRUPT_MARKER") {
        std::fs::write(marker, b"verification started")?;
        loop {
            std::thread::park();
        }
    }
    // A metadata-only edit on a newly generated file must survive failed verification.
    #[cfg(unix)]
    if std::env::var_os("FIXTURE_ROLLBACK_CONFLICT").is_some() {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            "src/mcp/tools/interrupted.rs",
            std::fs::Permissions::from_mode(0o644),
        )?;
        panic!("fixture verification failure after chmod");
    }
    OpenOptions::new()
        .append(true)
        .open("src/mcp/tools/mod.rs")?
        .write_all(b"\n// Concurrent fixture edit.\n")
}
