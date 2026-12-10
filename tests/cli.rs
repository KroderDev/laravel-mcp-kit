use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn project(requirement: &str) -> tempfile::TempDir {
    // Minimal scaffold-shaped projects for early exit checks; the real upstream application is
    // exercised separately (fixtures/laravel/verify.sh).
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Cargo.toml",
        &format!(
            r#"
[package]
name = "laravel-cli-test"
version = "0.0.0"
edition = "2024"

[lib]
name = "app"

[dependencies]
laravel-rust = {{ version = "{requirement}", default-features = false }}
"#
        ),
    );
    write(
        dir.path(),
        "src/main.rs",
        "fn main() { app::configure().run() }\n",
    );
    write(
        dir.path(),
        "src/lib.rs",
        "mod app;\npub mod config;\nmod console;\n",
    );
    write(dir.path(), "src/app.rs", "pub fn configure() {}\n");
    write(
        dir.path(),
        "src/config/mod.rs",
        "// application configuration\n",
    );
    write(
        dir.path(),
        "src/console/mod.rs",
        "// application commands\n",
    );
    dir
}

fn write(root: &Path, name: &str, content: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn init(root: &Path) -> Output {
    cli(root, &["init", "--dry-run"])
}

fn cli(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cargo-laravel-mcp"))
        .current_dir(root)
        .arg("laravel-mcp")
        .args(args)
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn competing_commands_stop_before_planning_without_a_journal() {
    let fixture = project("=0.0.0");
    let root = fixture.path();
    let lock = fs::File::open(root).unwrap();
    lock.try_lock().unwrap();
    for args in [
        &["init"][..],
        &["init", "--dry-run"],
        &["doctor"],
        &["add", "tool", "Example"],
    ] {
        let output = cli(&root.join("src"), args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success()
                && stderr.contains("another Laravel MCP Kit command is running"),
            "{stderr}"
        );
    }
    assert!(!root.join(".laravel-mcp-recovery").exists());
    assert!(!root.join("Cargo.lock").exists());
    drop(lock);
    assert!(
        String::from_utf8_lossy(&init(root).stderr)
            .contains("unsupported Laravel Rust requirement")
    );
}

#[test]
fn incomplete_active_journal_is_preserved_without_assuming_no_writes() {
    let fixture = project("*");
    let root = fixture.path();
    write(
        root,
        ".laravel-mcp-recovery/before/src/lib.rs",
        "original source\n",
    );
    let output = init(root);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains("incomplete or unrecognized recovery journal"),
        "{stderr}"
    );
    assert_eq!(
        fs::read_to_string(root.join(".laravel-mcp-recovery/before/src/lib.rs")).unwrap(),
        "original source\n"
    );
    assert!(!root.join("Cargo.lock").exists());
}

#[test]
fn legacy_markers_do_not_identify_a_revision_even_if_they_parse() {
    let fixture = project("*");
    let root = fixture.path();
    for marker in [
        "template = \"v1\"\n",
        "# development install\ntemplate = 'v1'\n",
    ] {
        write(root, ".laravel-mcp.toml", marker);
        for args in [&["doctor"][..], &["init"], &["add", "tool", "Sample"]] {
            let output = cli(root, args);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                !output.status.success() && stderr.contains("ambiguous legacy template `v1`"),
                "{stderr}"
            );
        }
        assert_eq!(
            fs::read_to_string(root.join(".laravel-mcp.toml")).unwrap(),
            marker
        );
    }
    assert!(!root.join("Cargo.lock").exists());
}

#[test]
fn doctor_distinguishes_unknown_schema_template_and_provenance() {
    let fixture = project("*");
    let root = fixture.path();
    for (marker, expected) in [
        ("schema_version = 99\n", "use a CLI that supports schema 99"),
        ("schema_version = '1'\n", "invalid integer schema_version"),
        (
            "schema_version = 1\ntemplate_revision = 'r99'\n",
            "unsupported template revision `r99`",
        ),
        (
            "schema_version = 1\ntemplate_revision = 'r1'\ninstalled_by = '0.1.9'\nlaravel_version = '0.3.0'\nrmcp_version = '3.14.0'\n",
            "records rmcp_version = `3.14.0`",
        ),
    ] {
        write(root, ".laravel-mcp.toml", marker);
        let output = cli(root, &["doctor"]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && stderr.contains(expected),
            "{stderr}"
        );
        assert_eq!(
            fs::read_to_string(root.join(".laravel-mcp.toml")).unwrap(),
            marker
        );
    }
}

#[test]
fn doctor_identifies_the_baseline_even_when_the_live_laravel_requirement_is_unsupported() {
    let fixture = project("=0.0.0");
    let root = fixture.path();
    write(
        root,
        ".laravel-mcp.toml",
        "schema_version = 1\ntemplate_revision = 'r1'\ninstalled_by = '0.1.9'\nlaravel_version = '0.3.0'\nrmcp_version = '3.13.0'\n",
    );
    let output = cli(root, &["doctor"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("Recorded template revision r1 (installed by CLI 0.1.9")
    );
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unsupported Laravel Rust requirement")
    );
}

#[test]
fn init_refuses_an_unsupported_framework_before_resolving_or_writing() {
    let fixture = project("=0.0.0");
    let output = init(fixture.path());
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unsupported Laravel Rust requirement")
    );
    assert!(!fixture.path().join("Cargo.lock").exists());
    assert!(!fixture.path().join("src/mcp").exists());
}

#[test]
fn init_refuses_an_existing_directory_style_mcp_command() {
    let fixture = project("*");
    let original = "// my application already owns this module\n";
    let module = "src/console/mcp/mod.rs";
    write(fixture.path(), module, original);
    let output = init(fixture.path());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains(module),
        "{stderr}"
    );
    assert_eq!(
        fs::read_to_string(fixture.path().join(module)).unwrap(),
        original
    );
    assert!(!fixture.path().join("Cargo.lock").exists());
}

#[test]
fn init_detects_a_duplicate_laravel_command_with_an_escaped_name() {
    let fixture = project("*");
    write(
        fixture.path(),
        "src/console/mod.rs",
        r#"#[laravel::command("mcp\x3aserve", long_running)] async fn already_here() {}"#,
    );
    let output = init(fixture.path());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains("found 1 registrations"),
        "{stderr}"
    );
    assert!(!fixture.path().join("Cargo.lock").exists());
}

#[test]
fn init_detects_a_named_laravel_command_before_planning() {
    let fixture = project("*");
    write(
        fixture.path(),
        "src/console/mod.rs",
        r#"#[laravel::command(name = "mcp:serve")] struct Existing;"#,
    );
    let output = init(fixture.path());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains("found 1 registrations"),
        "{stderr}"
    );
    assert!(!fixture.path().join("Cargo.lock").exists());
}

#[test]
fn init_refuses_an_existing_command_alias() {
    let fixture = project("*");
    write(
        fixture.path(),
        "src/console/mod.rs",
        r#"#[laravel::command("existing", alias = "mcp:serve")] async fn existing() {}"#,
    );
    let output = init(fixture.path());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains("found 1 registrations"),
        "{stderr}"
    );
    assert!(!fixture.path().join("Cargo.lock").exists());
}
