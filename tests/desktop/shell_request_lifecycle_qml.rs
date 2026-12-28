//! Exercise stale request and selection boundaries in the actual QML components.
mod private_qml_root;
use std::env;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn shell_request_lifecycle() {
    let root = private_qml_root::create().unwrap();
    let result = exercise(&root);
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}

fn exercise(root: &std::path::Path) -> std::io::Result<()> {
    let source_path = std::path::Path::new(file!()).canonicalize()?;
    let shell = source_path
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("res/lumen-desktop/shell");
    let bin = root.join("bin");
    fs::create_dir(&bin)?;
    let search = bin.join("search-peer");
    let compiled = Command::new("rustc")
        .args([
            "--edition=2024",
            "-Dwarnings",
            source_path
                .with_file_name("shell_request_search_stub.rs")
                .to_str()
                .unwrap(),
            "-o",
            search.to_str().unwrap(),
        ])
        .status()?;
    assert!(compiled.success(), "search peer compilation failed");
    fs::write(
        root.join("shell.qml"),
        include_str!("shell_request_lifecycle_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display()))
            .replace(
                "LUMEN_TRUE",
                &env::var("LUMEN_TEST_TRUE").expect("Nix test true path"),
            )
            .replace("LUMEN_SEARCH_PEER", &search.display().to_string()),
    )?;
    let output = offscreen_shell::run(
        Command::new("dbus-run-session")
            .args(["--", "quickshell", "-p", root.to_str().unwrap()])
            .env(
                "PATH",
                format!("{}:{}", bin.display(), env::var("PATH").unwrap_or_default()),
            )
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}/no-system", root.display()),
            )
            .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
            .env("PIPEWIRE_REMOTE", "no-pipewire"),
        root,
        1200,
    )?;
    verify(output)
}

fn verify(output: std::process::Output) -> std::io::Result<()> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success()
            && combined.contains("PASS shell request lifecycle")
            && !combined.contains("FAIL ")
            && !combined.contains("Error:"),
        "quickshell status: {}\n{combined}",
        output.status
    );
    Ok(())
}
