// This runs during cargo check after the CLI has installed its plan. The
// comment is a valid Rust edit, so compilation succeeds and verification must
// notice the conflict independently of Cargo's exit status.
fn main() -> std::io::Result<()> {
    use std::{fs::OpenOptions, io::Write};
    println!("cargo:rerun-if-env-changed=FIXTURE_INTERRUPT_MARKER");
    println!("cargo:rerun-if-env-changed=FIXTURE_ROLLBACK_CONFLICT");
    println!("cargo:rerun-if-env-changed=FIXTURE_READ_ONLY");
    if let Some(marker) = std::env::var_os("FIXTURE_INTERRUPT_MARKER") {
        std::fs::write(marker, b"verification started")?;
        loop {
            std::thread::park();
        }
    }
    #[cfg(unix)]
    if let Ok(scope) = std::env::var("FIXTURE_READ_ONLY") {
        use std::os::unix::fs::PermissionsExt;
        let (dir, mode) = match scope.as_str() {
            "root" => (".", 0o500),
            "journal" => (".laravel-mcp-recovery/after/src/mcp/tools", 0o500),
            "tools" => ("src/mcp/tools", 0o400),
            _ => panic!("unknown read-only scope"),
        };
        return std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode));
    }
    // A metadata-only edit on a newly generated file must survive failed verification.
    #[cfg(unix)]
    if let Ok(conflict) = std::env::var("FIXTURE_ROLLBACK_CONFLICT") {
        use std::os::unix::fs::PermissionsExt;
        if conflict == "partial-save" {
            return std::fs::write("src/mcp/tools/mod.rs", b"// caf\xc3");
        }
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
