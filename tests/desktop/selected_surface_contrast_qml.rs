//! Verify actual selected rows and calendar fills across resolved appearance palettes.
mod private_qml_root;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn selected_surface_contrast() {
    let root = private_qml_root::create().unwrap();
    let result = exercise(&root);
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}

fn palettes() -> std::io::Result<(Vec<String>, String)> {
    let mut cases = Vec::new();
    let mut initial = String::new();
    for mode in ["light", "dark"] {
        for accent in [
            "blue", "purple", "pink", "red", "orange", "yellow", "green", "graphite",
        ] {
            for contrast in [false, true] {
                let result = Command::new("lumen-appearance")
                    .args([
                        "--resolve-palette",
                        mode,
                        accent,
                        if contrast { "true" } else { "false" },
                    ])
                    .output()?;
                assert!(
                    result.status.success(),
                    "appearance resolver: {}",
                    String::from_utf8_lossy(&result.stderr)
                );
                let colors = String::from_utf8_lossy(&result.stdout);
                let colors = colors.trim();
                assert!(
                    colors.starts_with('{') && colors.ends_with('}'),
                    "invalid palette: {colors}"
                );
                if initial.is_empty() {
                    initial = colors.to_owned();
                }
                cases.push(format!(
                    r#"{{"mode":"{mode}","accent":"{accent}","colors":{colors}}}"#
                ));
            }
        }
    }
    assert_eq!(cases.len(), 32);
    Ok((cases, initial))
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
    let palette = include_str!("../../res/lumen-desktop/appearance/palette.json");
    let font = palette
        .lines()
        .find(|line| line.trim_start().starts_with("\"font\""))
        .unwrap()
        .split_once(':')
        .unwrap()
        .1
        .trim()
        .trim_end_matches(',');
    let (cases, initial) = palettes()?;
    let appearance = root.join("appearance.json");
    fs::write(
        &appearance,
        format!(r#"{{"font":{font},"palette":{initial},"preferences":{{}}}}"#),
    )?;
    fs::write(
        root.join("shell.qml"),
        include_str!("selected_surface_contrast_fixture.qml")
            .replace("LUMEN_ASSETS", &format!("file:{}", shell.display()))
            .replace("LUMEN_CASES", &format!("[{}]", cases.join(","))),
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
            .env("LUMEN_APPEARANCE_STATE", appearance),
        root,
        1000,
    )?;
    verify(output)
}

fn verify(output: std::process::Output) -> std::io::Result<()> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success()
            && combined.contains("SELECTED_CONTRAST_PASS 32")
            && ![
                "SELECTED_CONTRAST_FAIL",
                "Binding loop",
                "ReferenceError:",
                "TypeError:",
                "Failed to load configuration"
            ]
            .iter()
            .any(|marker| combined.contains(marker)),
        "quickshell status: {}\n{combined}",
        output.status
    );
    Ok(())
}
