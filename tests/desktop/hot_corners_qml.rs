//! Exercise the visible and accessible connectivity states in real QML.
mod private_qml_root;
use std::env;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn hot_corners() {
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
    let compiled = Command::new("rustc")
        .args([
            "--edition=2024",
            "-Dwarnings",
            source_path
                .with_file_name("hot_corners_stub.rs")
                .to_str()
                .unwrap(),
            "-o",
            bin.join("lumen-hot-corners").to_str().unwrap(),
        ])
        .status()?;
    assert!(compiled.success(), "Hot Corners stub compilation failed");
    fs::write(
        root.join("shell.qml"),
        include_str!("hot_corners_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display())),
    )?;
    let output = offscreen_shell::run(
        Command::new("quickshell")
            .args(["-p", root.to_str().unwrap()])
            .env("LUMEN_HOT_CORNERS_SAVED", root.join("saved.json"))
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
            && combined.contains("HOT_CORNERS_PASS")
            && !combined.contains("HOT_CORNERS_FAIL "),
        "quickshell status: {}\n{combined}",
        output.status
    );
    let saved = fs::read_to_string(root.join("saved.json"))?;
    assert!(
        saved.contains("\"action\":\"overview\"")
            && saved.contains("\"modifiers\":[\"super\",\"shift\"]"),
        "unexpected saved Hot Corners state: {saved}"
    );
    Ok(())
}
