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

fn assert_init_refused(root: &Path, reason: &str) {
    let output = init(root);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains(reason),
        "{stderr}"
    );
    assert!(!root.join("Cargo.lock").exists());
    assert!(!root.join("src/mcp").exists());
}

fn cli(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cargo-laravel-mcp"))
        .current_dir(root)
        .arg("laravel-mcp")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn doctor_and_add_point_uninitialized_apps_to_a_safe_preview() {
    let fixture = project("*");
    let root = fixture.path();
    for args in [&["doctor"][..], &["add", "tool", "GetProfile"]] {
        let output = cli(&root.join("src"), args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && stderr.contains("cargo laravel-mcp init --dry-run"),
            "{stderr}"
        );
    }
    assert!(!root.join("src/mcp").exists());
    assert!(!root.join("Cargo.lock").exists());
}

#[test]
fn add_rejects_names_that_normalize_to_rust_2024_keywords_before_setup() {
    let fixture = project("*");
    for name in ["Type", "Gen"] {
        let output = cli(fixture.path(), &["add", "tool", name]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && stderr.contains("not a usable Rust tool module name"),
            "{name}: {stderr}"
        );
    }
    assert!(!fixture.path().join("src/mcp").exists());
    assert!(!fixture.path().join("Cargo.lock").exists());
}

#[test]
fn add_rejects_names_that_exceed_the_limit_after_normalization() {
    let fixture = project("*");
    let root = fixture.path();
    let name = "AbCdEfGh".repeat(8);
    let output = cli(root, &["add", "tool", &name]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains("exceeds 64 characters after normalization"),
        "{stderr}"
    );
    assert!(!root.join("src/mcp").exists());
    assert!(!root.join(".laravel-mcp-recovery").exists());
    assert!(!root.join("Cargo.lock").exists());
}

#[test]
fn add_validates_tool_names_before_checking_the_integration() {
    let fixture = project("*");
    for name in ["../outside", "9Lives", "café", &"a".repeat(65)] {
        let output = cli(fixture.path(), &["add", "tool", name]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && stderr.contains("ASCII Rust-style tool name"),
            "{name}: {stderr}"
        );
    }
}

#[cfg(unix)]
#[test]
fn init_does_not_follow_links_to_another_projects_manifest_or_source() {
    use std::os::unix::fs::symlink;

    let owner = project("*");
    for path in ["Cargo.toml", "src/config/mod.rs"] {
        let fixture = project("*");
        let root = fixture.path();
        let linked = owner.path().join(path);
        let original = fs::read(&linked).unwrap();
        fs::remove_file(root.join(path)).unwrap();
        symlink(&linked, root.join(path)).unwrap();
        let output = cli(&root.join("src"), &["init"]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && stderr.contains("regular") && stderr.contains(path),
            "{path}: {stderr}"
        );
        assert!(root.join(path).is_symlink());
        assert_eq!(fs::read(linked).unwrap(), original);
        assert!(!root.join("Cargo.lock").exists());
        assert!(!owner.path().join("Cargo.lock").exists());
    }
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
        !output.status.success() && stderr.contains("preserve the journal"),
        "{stderr}"
    );
    assert_eq!(
        fs::read_to_string(root.join(".laravel-mcp-recovery/before/src/lib.rs")).unwrap(),
        "original source\n"
    );
    assert!(!root.join("Cargo.lock").exists());
}

#[test]
fn a_partial_integration_is_left_untouched() {
    let fixture = project("*");
    let root = fixture.path();
    let path = "src/mcp/tools/example.rs";
    let custom_source = "// Application-owned customization\n";
    write(root, path, custom_source);
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap()
        + "mcp_sdk = { package = 'rmcp', version = '3' }\n";
    write(root, "Cargo.toml", &manifest);
    for args in [&["doctor"][..], &["init"], &["add", "tool", "Sample"]] {
        let output = cli(root, args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && stderr.contains("found 0 registrations of `mcp:serve`"),
            "{stderr}"
        );
        assert_eq!(fs::read_to_string(root.join(path)).unwrap(), custom_source);
        assert_eq!(
            fs::read_to_string(root.join("Cargo.toml")).unwrap(),
            manifest
        );
        assert!(!root.join(".laravel-mcp-recovery").exists());
    }
    assert!(!root.join("Cargo.lock").exists());
}

#[test]
fn init_requires_a_standalone_app_with_unambiguous_build_targets() {
    let outside = tempfile::tempdir().unwrap();
    assert_init_refused(outside.path(), "no Cargo.toml found");

    let fixture = project("*");
    let root = fixture.path();
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    write(
        root,
        "Cargo.toml",
        &manifest.replace("\"app\"", "\"custom\""),
    );
    assert_init_refused(root, "`app` library");

    write(root, "Cargo.toml", &manifest);
    write(root, "src/bin/admin.rs", "fn main() {}");
    assert_init_refused(root, "exactly one binary");
}

#[test]
fn init_never_stages_a_cargo_target_outside_the_application() {
    let fixture = project("*");
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("app");
    fs::rename(fixture.path(), &root).unwrap();
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap()
        + "[[example]]\nname='shared'\npath='../shared.rs'\n";
    write(&root, "Cargo.toml", &manifest);
    write(parent.path(), "shared.rs", "fn main() {}");
    assert_init_refused(&root, "Cargo target");
    assert_eq!(
        fs::read_to_string(parent.path().join("shared.rs")).unwrap(),
        "fn main() {}"
    );
}

#[test]
fn init_refuses_to_edit_a_shared_workspace_lockfile() {
    let fixture = project("*");
    let root = fixture.path();
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    write(
        root,
        "Cargo.toml",
        &(manifest + "[workspace]\nmembers = ['worker']\n"),
    );
    write(
        root,
        "worker/Cargo.toml",
        "[package]\nname='worker'\nversion='0.1.0'\n",
    );
    write(root, "worker/src/main.rs", "fn main() {}");
    assert_init_refused(root, "multi-package");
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
fn init_does_not_rewrite_unsupported_dependency_declarations() {
    let fixture = project("*");
    let root = fixture.path();
    let base = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    for (declaration, reason) in [
        (
            "tokio = { version = '1', optional = true }",
            "non-optional dependency on tokio",
        ),
        (
            "telemetry = { path = 'telemetry' }",
            "direct crates.io dependencies",
        ),
        (
            "[patch.crates-io]\ntelemetry = { path = 'telemetry' }",
            "[patch] is not supported",
        ),
    ] {
        let manifest = format!("{base}{declaration}\n");
        write(root, "Cargo.toml", &manifest);
        assert_init_refused(root, reason);
        assert_eq!(
            fs::read_to_string(root.join("Cargo.toml")).unwrap(),
            manifest
        );
    }
    let optional = base.replace("default-features = false", "optional = true");
    write(root, "Cargo.toml", &optional);
    assert_init_refused(root, "non-optional crates.io Laravel Rust");

    let inline = format!(
        "dependencies = {{ laravel-rust = '*' }}\n{}",
        base.split_once("[dependencies]").unwrap().0
    );
    write(root, "Cargo.toml", &inline);
    assert_init_refused(root, "expected [dependencies] to be a standard TOML table");
    assert_eq!(fs::read_to_string(root.join("Cargo.toml")).unwrap(), inline);
}

#[test]
fn init_leaves_custom_bootstraps_and_module_declarations_alone() {
    let incomplete = project("*");
    fs::remove_file(incomplete.path().join("src/config/mod.rs")).unwrap();
    assert_init_refused(incomplete.path(), "expected src/config/mod.rs");

    for (path, source, reason) in [
        (
            "src/main.rs",
            "fn main() { app::factory()().run() }",
            "synchronous",
        ),
        (
            "src/app.rs",
            "pub fn setup() {}",
            "missing Laravel configure",
        ),
        (
            "src/lib.rs",
            "mod app; mod config; #[cfg(test)] mod console;",
            "external `console`",
        ),
        (
            "src/config/mod.rs",
            "pub mod mcp {}",
            "existing `mcp` module",
        ),
        (
            "src/console/mod.rs",
            "mod r#mcp {}",
            "existing `mcp` module",
        ),
    ] {
        let fixture = project("*");
        let root = fixture.path();
        write(root, path, source);
        let output = init(root);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && stderr.contains(reason),
            "{path}: {stderr}"
        );
        assert_eq!(fs::read_to_string(root.join(path)).unwrap(), source);
        assert!(!root.join("Cargo.lock").exists());
    }
}

#[test]
fn init_refuses_both_rust_module_layouts_before_resolving() {
    let original = "// my application already owns this module\n";
    for module in [
        "src/console/mcp/mod.rs",
        "src/mcp/server.rs",
        "src/mcp/server/mod.rs",
        "src/mcp/tools.rs",
    ] {
        let fixture = project("*");
        let root = fixture.path();
        write(root, module, original);
        let output = init(root);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && stderr.contains(module),
            "{module}: {stderr}"
        );
        assert_eq!(fs::read_to_string(root.join(module)).unwrap(), original);
        assert!(!root.join("Cargo.lock").exists());
    }
}

#[test]
fn init_reports_unparseable_command_source_before_planning() {
    let fixture = project("*");
    let root = fixture.path();
    let path = "src/console/unpublished.rs";
    let unfinished = r#"#[laravel::command("mcp:serve")] fn pending() {"#;
    write(root, path, unfinished);
    let output = cli(root, &["init"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains("parsing") && stderr.contains(path),
        "{stderr}"
    );
    assert_eq!(fs::read_to_string(root.join(path)).unwrap(), unfinished);
    assert!(!root.join(".laravel-mcp-recovery").exists());
    assert!(!root.join("Cargo.lock").exists());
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

#[test]
fn init_detects_command_collisions_with_raw_rust_identifiers() {
    let fixture = project("*");
    let root = fixture.path();
    let source = r#"#[laravel::r#command("other", visible_alias = "mcp:serve")] struct Other;"#;
    write(root, "src/console/mod.rs", source);
    assert_init_refused(root, "found 1 registrations");
}

#[test]
fn init_detects_mcp_in_a_laravel_commands_list_of_clap_aliases() {
    let fixture = project("*");
    let root = fixture.path();
    for key in ["aliases", "visible_aliases"] {
        let command = format!(
            r#"#[derive(clap::Parser)]
#[command(name = "internal:serve", {key} = ["dev:serve", "mcp:serve"])]
struct Serve;

#[laravel::console::command]
impl Serve {{
    async fn handle(self) -> laravel::Result<()> {{ Ok(()) }}
}}
"#
        );
        write(root, "src/console/mod.rs", &command);
        assert_init_refused(root, "found 1 registrations");
        assert_eq!(
            fs::read_to_string(root.join("src/console/mod.rs")).unwrap(),
            command
        );
    }
}
