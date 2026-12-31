use super::*;

pub(super) fn baseline(
    options: &Options,
    assets: &std::path::Path,
    seams: &mut Vec<Value>,
) -> Result<()> {
    if let Some(window) = &options.window_source {
        let mut baseline = fs::read_to_string(immutable(window)?)?;
        for (old, new) in [
            (
                "id:actions;onOpened:",
                "id:actions;objectName:\"files-actions-menu\";onOpened:",
            ),
            (
                "required property var modelData;width:208;",
                "objectName:\"files-action-\"+modelData.action;required property var modelData;width:208;",
            ),
        ] {
            require(
                baseline.matches(old).count() == 1,
                "Window source marker missing",
            )?;
            baseline = baseline.replacen(old, new, 1);
        }
        let target = assets.join("shell/FilesWindow.qml");
        let original = fs::read_to_string(&target)?;
        replace_once(
            &target,
            &original,
            &baseline,
            "Immutable candidate FilesWindow source",
            seams,
        )?;
    }
    Ok(())
}

pub(super) fn patch_menu(
    out: &Path,
    assets: &std::path::Path,
    seams: &mut Vec<Value>,
) -> Result<()> {
    replace_once(
        &assets.join("shell/NearbySharingState.qml"),
        "readonly property bool configured:!!(Quickshell.env(\"LUMEN_NEARBY_SHARING_PROVIDER\") || \"\")",
        "readonly property bool configured:true",
        "Enable private sharing row",
        seams,
    )?;
    replace_once(
        &assets.join("shell/NearbySharingState.qml"),
        "function refresh(){if(configured && !sharingReader.running)sharingReader.running=true;}",
        "function refresh(){}",
        "Prevent transport launch",
        seams,
    )?;
    replace_once(
        &assets.join("shell/AppLaunch.qml"),
        "QtObject {",
        "QtObject {\n    property var recordedCommands:[]",
        "Record application commands",
        seams,
    )?;
    replace_once(
        &assets.join("shell/AppLaunch.qml"),
        "function run(command, workingDirectory) {",
        "function run(command, workingDirectory) {\n        \
            recordedCommands=recordedCommands.concat([command]);return;",
        "Record without dispatch",
        seams,
    )?;
    fs::write(
        out.join("fixture-seams.json"),
        serde_json::to_vec_pretty(seams)?,
    )?;
    Ok(())
}
