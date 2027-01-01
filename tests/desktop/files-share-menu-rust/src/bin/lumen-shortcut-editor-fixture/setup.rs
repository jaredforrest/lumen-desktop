use super::*;

pub(super) fn install(manifest: &Value, validator: &str, root: &Path) -> Result<PathBuf> {
    fs::create_dir_all(root.join("bin"))?;
    fs::create_dir_all(root.join("runtime"))?;
    store(root.join("manifest.json"), manifest)?;
    let socket = compositor(root)?;
    symlink(env::current_exe()?, root.join("bin/lumen-nix-settings"))?;
    symlink(validator, root.join("bin/lumen-shortcuts"))?;
    let layout = manifest["layout"]
        .as_str()
        .ok_or("Layout observer missing")?;
    immutable(Path::new(layout))?;
    symlink(layout, root.join("bin/lumen-shortcut-layout"))?;
    Ok(socket)
}

pub(super) fn environment(
    options: &Options,
    manifest_path: &std::path::Path,
    root: &Path,
    socket: &std::path::Path,
) -> Result<std::collections::BTreeMap<String, String>> {
    let mut values = private_environment()?;
    let installed = launcher_environment(&options.launcher)?;
    for key in ["QML_IMPORT_PATH", "QT_PLUGIN_PATH", "LUMEN_DESKTOP_ASSETS"] {
        if let Some(value) = installed.get(key) {
            values.insert(key.into(), value.clone());
        }
    }
    values.insert(
        "FONTCONFIG_FILE".into(),
        options.fontconfig.display().to_string(),
    );
    values.insert(
        "XDG_RUNTIME_DIR".into(),
        root.join("runtime").display().to_string(),
    );
    values.insert(
        "XDG_CONFIG_HOME".into(),
        root.join("config").display().to_string(),
    );
    values.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            root.join("bin").display(),
            installed.get("PATH").ok_or("Installed PATH")?
        ),
    );
    values.insert("SHORTCUT_FIXTURE_ROOT".into(), root.display().to_string());
    values.insert("SWAYSOCK".into(), socket.display().to_string());
    values.insert(
        "SHORTCUT_FIXTURE_MANIFEST".into(),
        manifest_path.display().to_string(),
    );
    Ok(values)
}

pub(super) fn read_only(
    manifest: &Value,
    (helper, root): (&str, &Path),
    values: &std::collections::BTreeMap<String, String>,
    config: &std::path::Path,
    initial: &Value,
) -> Result<Value> {
    publish(&manifest["readOnly"], config)?;
    store(root.join("settings.json"), &initial["settings"])?;
    fs::write(root.join("mode"), "publish")?;
    let read_only = invoke(helper, &json!({"action":"status"}), values)?;
    require(
        read_only["editable"] == false,
        "Default editor must be read-only",
    )?;
    let refused = invoke(
        helper,
        &json!({"action":"set","id":"window.fullscreen.toggle","chord":"Mod4+Control+x",
                "generation":read_only["generation"]}),
        values,
    )?;
    require(
        refused["exitSuccess"] == false && !root.join("calls.jsonl").exists(),
        "Read-only edit reached settings",
    )?;
    publish(&initial["bundle"], config)?;
    activate(&initial["bundle"], root, manifest, values)?;
    Ok(refused)
}
