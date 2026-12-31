use super::*;

pub(super) fn install(o: &Options, f: &mut Session) -> Result<(PathBuf, PathBuf)> {
    let installed = PathBuf::from(
        f.env
            .get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Installed shell assets missing")?,
    );
    let assets = f.out.join("assets");
    copy_tree(&installed, &assets)?;
    let shell = assets.join("shell");
    for name in ["CaptureState.qml", "CaptureReport.qml"] {
        ensure(
            fs::read(shell.join(name))?
                == fs::read(o.source.join("res/lumen-desktop/shell").join(name))?,
            format!("Installed capture source mismatch: {name}"),
        )?;
    }
    Ok((assets, shell))
}

pub(super) fn instrument(f: &mut Session, shell: &std::path::Path) -> Result<()> {
    patch(
        &shell.join("MenuBar.qml"),
        "id: bar",
        MENU_PROBE,
        &f.out.join("menu-probe-manifest.json"),
        "Read-only captureProbe geometry and hover introspection",
    )?;
    let shell_qml = shell.join("shell.qml");
    let original = fs::read_to_string(&shell_qml)?;
    let last = original.rfind('}').ok_or("Shell root closure absent")?;
    let mut modified = original.clone();
    modified.insert_str(last, SHELL_PROBE);
    fs::set_permissions(&shell_qml, fs::Permissions::from_mode(0o600))?;
    fs::write(&shell_qml, &modified)?;
    save(
        &f.out.join("shell-probe-manifest.json"),
        &json!({"originalSha256":sha_bytes(original.as_bytes()),"modifiedSha256":sha_bytes(modified.as_bytes()),
                "transformation":"Append read-only capture/status observer",
                "roundtrip":modified.replacen(SHELL_PROBE,"",1)==original}),
    )?;
    Ok(())
}

pub(super) fn path(o: &Options, f: &mut Session) -> Result<()> {
    let actual = find_program(&f.env, "lumen-capture-observation")?;
    fs::write(f.out.join("capture-real-path"), s(&actual))?;
    std::os::unix::fs::symlink(&o.shim, f.out.join("lumen-capture-observation"))?;
    f.set(
        "PATH",
        format!(
            "{}:{}",
            f.out.display(),
            f.env.get("PATH").ok_or("PATH absent")?
        ),
    );
    Ok(())
}

pub(super) fn appearance(f: &mut Session, assets: &std::path::Path) -> Result<()> {
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = PathBuf::from(f.env.get("XDG_STATE_HOME").ok_or("State home missing")?)
        .join("lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("Appearance parent")?)?;
    save(
        &appearance,
        &json!({"font":palette["font"],"palette":palette["light"],"preferences":{"reduceMotion":true}}),
    )?;
    Ok(())
}

fn patch(path: &Path, needle: &str, insertion: &str, manifest: &Path, label: &str) -> Result<()> {
    let original = fs::read_to_string(path)?;
    ensure(
        original.matches(needle).count() == 1,
        format!("{label} marker count"),
    )?;
    let modified = original.replacen(needle, &format!("{needle}{insertion}"), 1);
    ensure(
        modified.replacen(&format!("{needle}{insertion}"), needle, 1) == original,
        "QML patch roundtrip",
    )?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    fs::write(path, &modified)?;
    save(
        manifest,
        &json!({"originalSha256":sha_bytes(original.as_bytes()),"modifiedSha256":sha_bytes(modified.as_bytes()),
                "transformation":label,"roundtrip":true}),
    )?;
    Ok(())
}

fn find_program(env: &BTreeMap<String, String>, name: &str) -> Result<PathBuf> {
    for directory in env.get("PATH").ok_or("PATH absent")?.split(':') {
        let candidate = Path::new(directory).join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!("{name} absent from launcher PATH").into())
}
