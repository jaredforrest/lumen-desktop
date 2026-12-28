//! Exercise the visible and accessible connectivity states in real QML.
mod private_qml_root;
use std::env;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn clipboard_launcher() {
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
    let clipboard = bin.join("lumen-clipboard-history");
    let compiled = Command::new("rustc")
        .args([
            "--edition=2024",
            "-Dwarnings",
            source_path
                .with_file_name("clipboard_launcher_stub.rs")
                .to_str()
                .unwrap(),
            "-o",
            clipboard.to_str().unwrap(),
        ])
        .status()?;
    assert!(compiled.success(), "clipboard peer compilation failed");
    fs::write(
        root.join("shell.qml"),
        include_str!("clipboard_launcher_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display())),
    )?;
    let output = offscreen_shell::run(
        Command::new("quickshell")
            .args(["-p", root.to_str().unwrap()])
            .env("CLIPBOARD_FIXTURE", &root)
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
            && combined.contains("PASS clipboard launcher protocol")
            && !combined.contains("FAIL ")
            && !combined.contains("Error:"),
        "quickshell status: {}\n{combined}",
        output.status
    );
    let log = fs::read_to_string(root.join("commands.log"))?;
    let commands: Vec<_> = log.lines().collect();
    assert_eq!(commands.first(), Some(&"status"), "{log}");
    for expected in [
        "enable",
        "list\t--query\tcopied",
        "copy\tfixture-one",
        "clear",
    ] {
        assert!(commands.contains(&expected), "missing {expected}: {log}");
    }
    assert_eq!(commands.last(), Some(&"disable"), "{log}");
    Ok(())
}
