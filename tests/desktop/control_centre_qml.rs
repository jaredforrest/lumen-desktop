//! Exercise the visible and accessible connectivity states in real QML.
mod private_qml_root;
use std::env;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn control_centre() {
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
    let appearance = bin.join("lumen-appearance");
    let compiled = Command::new("rustc")
        .args([
            "--edition=2024",
            "-Dwarnings",
            source_path
                .with_file_name("control_centre_stub.rs")
                .to_str()
                .unwrap(),
            "-o",
            appearance.to_str().unwrap(),
        ])
        .status()?;
    assert!(compiled.success(), "Control Centre peer compilation failed");
    fs::copy(&appearance, bin.join("lumen-nearby-sharing"))?;
    fs::copy(&appearance, bin.join("lumen-system-controls"))?;
    fs::write(
        root.join("shell.qml"),
        include_str!("control_centre_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display())),
    )?;
    let output = offscreen_shell::run(
        Command::new("quickshell")
            .args(["-p", root.to_str().unwrap()])
            .env(
                "PATH",
                format!("{}:{}", bin.display(), env::var("PATH").unwrap_or_default()),
            )
            .env("FIXTURE_LOG", root.join("writes"))
            .env(
                "LUMEN_NEARBY_SHARING_PROVIDER",
                "/nix/store/synthetic-provider",
            )
            .env("LUMEN_NEARBY_SHARING_LABEL", "Fixture Sharing")
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}/no-system", root.display()),
            )
            .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
            .env("PIPEWIRE_REMOTE", "no-pipewire"),
        root,
        1000,
    )?;
    verify(output, root)
}

fn verify(output: std::process::Output, root: &std::path::Path) -> std::io::Result<()> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success()
            && combined.contains("FOCUS_EDITOR_PASS")
            && ![
                "FOCUS_EDITOR_FAIL",
                "Failed to load",
                "ReferenceError:",
                "TypeError:",
                "Unable to assign"
            ]
            .iter()
            .any(|marker| combined.contains(marker)),
        "quickshell status: {}\n{combined}",
        output.status
    );
    let writes = fs::read_to_string(root.join("writes"))?;
    assert!(
        writes.contains("order [") && writes.contains("hidden ["),
        "missing declarative writes: {writes}"
    );
    Ok(())
}
