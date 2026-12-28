//! Missing sharing configuration cannot launch a provider found on PATH.
mod private_qml_root;
use std::env;
use std::fs;
use std::os::unix::fs::symlink;
mod offscreen_shell;
use std::process::Command;

#[test]
fn nearby_sharing_defaults() {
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
    symlink(
        env::var("LUMEN_NEARBY_PROVIDER_STUB").unwrap(),
        bin.join("lumen-nearby-sharing"),
    )?;
    let marker = root.join("provider-executed");
    fs::write(
        root.join("shell.qml"),
        include_str!("nearby_sharing_defaults_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display())),
    )?;
    let output = offscreen_shell::run(
        Command::new("quickshell")
            .args(["-p", root.to_str().unwrap()])
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}/no-system", root.display()),
            )
            .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
            .env("PIPEWIRE_REMOTE", "no-pipewire")
            .env(
                "PATH",
                format!("{}:{}", bin.display(), env::var("PATH").unwrap()),
            )
            .env("LUMEN_PROVIDER_MARKER", &marker)
            .env_remove("LUMEN_NEARBY_SHARING_PROVIDER")
            .env_remove("LUMEN_NEARBY_SHARING_LABEL"),
        root,
        1000,
    )?;
    verify(output, &marker)
}

fn verify(output: std::process::Output, marker: &std::path::Path) -> std::io::Result<()> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success()
            && combined.contains("PASS unconfigured sharing remains inactive")
            && !combined.contains("FAIL "),
        "quickshell status: {}\n{combined}",
        output.status
    );
    assert!(!marker.exists(), "Unconfigured sharing launched a provider");
    Ok(())
}
