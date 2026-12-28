//! Exercise typed Settings destinations and the authored QML target names.
mod private_qml_root;
use std::fs;
mod offscreen_shell;
use std::process::Command;

fn authored_target(line: &str) -> Option<&str> {
    let value = line.split_once("\"target\":")?.1.trim_start();
    value.strip_prefix('"')?.split('"').next()
}

#[test]
fn target_is_independent_of_record_field_order() {
    assert_eq!(
        authored_target(r#"{"id":"entry","page":"Page","target":"control"}"#),
        Some("control")
    );
    assert_eq!(
        authored_target(r#"{"target": "control","id":"entry"}"#),
        Some("control")
    );
    assert_eq!(authored_target(r#"{"id":"entry"}"#), None);
}

#[test]
fn settings_search() {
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
    let source = include_str!("../../res/lumen-desktop/shell/SettingsSearch.js");
    let qml = fs::read_dir(&shell)?
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "qml")
        })
        .map(|entry| fs::read_to_string(entry.path()))
        .collect::<std::io::Result<Vec<_>>>()?
        .join("\n");
    for name in ["DesktopSearchControls.js", "PreferenceSearchControls.js"] {
        let records = fs::read_to_string(shell.join(name))?;
        verify_targets(&records, &qml);
        fs::write(root.join(name), records)?;
    }
    fs::write(root.join("SettingsSearch.js"), source)?;
    fs::write(
        root.join("shell.qml"),
        include_str!("settings_search_fixture.qml"),
    )?;
    let output = offscreen_shell::run(
        Command::new("quickshell").args(["-p", root.to_str().unwrap()]),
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
            && combined.contains("PASS typed settings destinations")
            && !combined.contains("FAIL "),
        "quickshell status: {}\n{combined}",
        output.status
    );
    Ok(())
}

fn verify_targets(source: &str, qml: &str) {
    assert!(source.contains("\"target\":"));
    for line in source.lines().filter(|line| line.contains("\"target\":")) {
        let target = authored_target(line).expect("Authored target must be a quoted string");
        if let Some(mode) = target.strip_prefix("settings-appearance-") {
            assert!(["light", "dark", "auto"].contains(&mode));
            assert!(qml.contains("objectName:\"settings-appearance-\"+modelData"));
        } else {
            assert!(
                qml.contains(&format!("objectName:\"{target}\"")),
                "Missing QML target: {target}"
            );
        }
    }
}
