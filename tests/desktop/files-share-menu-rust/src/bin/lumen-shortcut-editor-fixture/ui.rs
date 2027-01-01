use super::*;

pub(super) fn prepare(
    helper: &str,
    root: &Path,
    values: &mut std::collections::BTreeMap<String, String>,
    evidence: &[Value],
) -> Result<()> {
    store(
        root.join("process-result.json"),
        &json!({"passed":true,"cases":evidence,"groups":evidence.len(),"scope":"Real edit helper, actual validator and \
            immutable module configurations; disposable deployment provider"}),
    )?;
    fs::write(root.join("mode"), "publish")?;
    let assets = root.join("assets");
    copy_tree(Path::new("/source/res/lumen-desktop"), &assets)?;
    let palette = load(assets.join("appearance/palette.json"))?;
    let appearance = root.join("appearance.json");
    store(
        &appearance,
        &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{"textScale":1}}),
    )?;
    values.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    let state = assets.join("shell/ShortcutEditorState.qml");
    let mut seams = vec![];
    replace_once(
        &state,
        "command:[\"lumen-shortcut-settings\"]",
        &format!("command:[{}]", serde_json::to_string(helper)?),
        "Actual immutable raw helper; only executable resolution substitutes the pinned session wrapper",
        &mut seams,
    )?;
    store(root.join("qml-seams.json"), &json!(seams))?;
    Ok(())
}

pub(super) fn render(
    manifest: &Value,
    root: &Path,
    values: &std::collections::BTreeMap<String, String>,
    config: &std::path::Path,
    initial: &Value,
) -> Result<()> {
    for (name, width, editable) in [
        ("read-only", 320, false),
        ("compact", 320, true),
        ("regular", 520, true),
    ] {
        publish(
            if editable {
                &initial["bundle"]
            } else {
                &manifest["readOnly"]
            },
            config,
        )?;
        if editable {
            activate(&initial["bundle"], root, manifest, values)?;
        }
        store(root.join("settings.json"), &initial["settings"])?;
        let qml = root.join(format!("{name}.qml"));
        let screenshot = root.join(format!("{name}.png"));
        fs::write(
            &qml,
            include_str!("../../../shortcut_editor_fixture.qml")
                .replace("WIDTH", &width.to_string())
                .replace("EDITABLE", if editable { "true" } else { "false" })
                .replace("SCREENSHOT", &screenshot.display().to_string()),
        )?;
        let result = Command::new("timeout")
            .args(["20s", "quickshell", "-p"])
            .arg(qml)
            .env_clear()
            .envs(values)
            .output()?;
        let log = String::from_utf8_lossy(&result.stdout).to_string()
            + &String::from_utf8_lossy(&result.stderr);
        fs::write(root.join(format!("{name}.log")), &log)?;
        require(
            result.status.success()
                && log.contains(if editable {
                    "SHORTCUT_EDITOR_ACTUAL_PASS"
                } else {
                    "SHORTCUT_EDITOR_READONLY_PASS"
                }),
            &format!("Actual shortcut QML failed: {log}"),
        )?;
    }
    Ok(())
}

pub(super) fn report(
    manifest_path: &std::path::Path,
    root: &Path,
    evidence: &[Value],
) -> Result<()> {
    store(
        root.join("result.json"),
        &json!({"passed":true,"groups":evidence.len(),"cases":evidence,"moduleManifest":manifest_path,
            "scope":"Real Rust edit process and validator; real immutable Nix module generations; disposable \
            settings/deployment transport only, no host activation"}),
    )?;
    Ok(())
}
