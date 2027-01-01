//! Exercise the visible and accessible connectivity states in real QML.
mod private_qml_root;
use std::env;
use std::fs;
mod offscreen_shell;
use std::process::Command;

#[test]
fn force_quit() {
    let root = private_qml_root::create().unwrap();
    let result = exercise(&root);
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}

fn exercise(root: &std::path::Path) -> std::io::Result<()> {
    let (source_path, fixture) = prepare_dialog(root)?;
    let helper = root.join("lumen-application-control");
    let compiled = Command::new("rustc")
        .args([
            "--edition=2024",
            "-Dwarnings",
            source_path
                .with_file_name("force_quit_stub.rs")
                .to_str()
                .unwrap(),
            "-o",
            helper.to_str().unwrap(),
        ])
        .status()?;
    assert!(compiled.success(), "Force Quit peer compilation failed");
    fs::write(
        fixture.join("shell.qml"),
        include_str!("force_quit_fixture.qml"),
    )?;
    let output = offscreen_shell::run(
        Command::new("quickshell")
            .args(["-p", fixture.to_str().unwrap()])
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    root.display(),
                    env::var("PATH").unwrap_or_default()
                ),
            )
            .env("LUMEN_FORCE_QUIT_CALLS", root.join("calls.log"))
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
            && combined.contains("PASS Force Quit selection identity and explicit confirmation")
            && !combined.contains("FAIL "),
        "quickshell status: {}\n{combined}",
        output.status
    );
    let calls = fs::read_to_string(root.join("calls.log"))?;
    let cancels: Vec<_> = calls
        .lines()
        .filter_map(|line| line.strip_prefix("cancel\t"))
        .collect();
    let confirms: Vec<_> = calls
        .lines()
        .filter_map(|line| line.strip_prefix("confirm\t"))
        .collect();
    assert_eq!(cancels, ["00000000000000000000000000000002"], "{calls}");
    assert_eq!(confirms, ["00000000000000000000000000000004"], "{calls}");
    Ok(())
}
fn prepare_dialog(
    root: &std::path::Path,
) -> std::io::Result<(std::path::PathBuf, std::path::PathBuf)> {
    let source_path = std::path::Path::new(file!()).canonicalize()?;
    let shell = source_path
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("res/lumen-desktop/shell");
    let fixture = root.join("fixture");
    fs::create_dir(&fixture)?;
    for name in [
        "PanelSurface.qml",
        "PanelLabel.qml",
        "ControlRow.qml",
        "FocusFlickable.qml",
        "DesktopScrollBar.qml",
        "ScrollGeometry.js",
    ] {
        fs::copy(shell.join(name), fixture.join(name))?;
    }
    let dialog = fs::read_to_string(shell.join("ForceQuitDialog.qml"))?;
    let dialog = dialog.replacen("PanelWindow {", "Rectangle {", 1).replacen(
        "    anchors {top:true;bottom:true;left:true;right:true}",
        "    property var screen:null\n    width:800;height:600",
        1,
    );
    let dialog = dialog
        .lines()
        .filter(|line| {
            !["exclusionMode:", "WlrLayershell."]
                .iter()
                .any(|prefix| line.trim_start().starts_with(prefix))
        })
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(fixture.join("ForceQuitDialog.qml"), dialog)?;
    fs::write(
        fixture.join("qmldir"),
        "singleton Theme 1.0 Theme.qml\nForceQuitDialog 1.0 ForceQuitDialog.qml\nPanelSurface 1.0 \
            PanelSurface.qml\nPanelLabel 1.0 PanelLabel.qml\nControlRow 1.0 ControlRow.qml\nFocusFlickable 1.0 \
            FocusFlickable.qml\nDesktopScrollBar 1.0 DesktopScrollBar.qml\n",
    )?;
    fs::write(
        fixture.join("Theme.qml"),
        DIALOG_THEME,
    )?;
    Ok((source_path, fixture))
}

const DIALOG_THEME: &str =
        "pragma Singleton\nimport QtQuick\nQtObject {property real textScale:1;\
         property var preferences:({});\
         function textSize(value){return value;}function textRole(role){return 13;}property string font:\"Sans\";\
         property color errorText:\"#b42318\";\
         property string outline:\"#999999\";\
         property string popoverMaterial:\"#eeeeee\";\
         property bool dark:false;\
         property var colors:({background:\"#eeeeee\",\
         hover:\"#dddddd\",\
         field:\"#ffffff\",\
         accent:\"#0088ff\",\
         text:\"#000000\",\
         muted:\"#666666\"})}";
