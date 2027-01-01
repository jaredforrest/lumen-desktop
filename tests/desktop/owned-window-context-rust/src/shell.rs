use super::*;
fn qml_value(path: &Path) -> Result<String> {
    Ok(serde_json::to_string(&path.display().to_string())?)
}
pub(super) fn documents(vars: &Environment) -> Result<(PathBuf, PathBuf)> {
    let folder = PathBuf::from(vars.get("HOME").ok_or("Private HOME missing")?).join("First");
    fs::create_dir(&folder)?;
    let document = folder.join("selected.txt");
    fs::write(&document, "Synthetic document for main/utility ownership")?;
    let applications = PathBuf::from(
        vars.get("XDG_DATA_HOME")
            .ok_or("Private data home missing")?,
    )
    .join("applications");
    fs::create_dir_all(&applications)?;
    fs::write(
        applications.join("lumen-files.desktop"),
        "[Desktop Entry]\nType=Application\nName=Files\nExec=true\nIcon=folder\n",
    )?;
    Ok((folder, document))
}
pub(super) fn prepare_shell(
    out: &Path,
    vars: &Environment,
    options: &Options,
    folder: &Path,
    document: &Path,
) -> Result<PathBuf> {
    let assets_source = PathBuf::from(
        vars.get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Packaged assets missing")?,
    );
    let assets = out.join("assets");
    copy_tree(&assets_source, &assets)?;
    let share = env::current_exe()?
        .parent()
        .ok_or("Fixture bin missing")?
        .parent()
        .ok_or("Fixture prefix missing")?
        .join("share/lumen-owned-window-context-fixture");
    let mut qml = out.join("shell.qml");
    let folder_value = qml_value(&folder)?;
    let document_value = qml_value(&document)?;
    let standalone = fs::read_to_string(share.join("standalone.qml"))?
        .replace("@FOLDER@", &folder_value)
        .replace("@DOCUMENT@", &document_value);
    fs::write(&qml, &standalone)?;
    if options.full_shell {
        qml = full_shell(vars, &assets, out, &share, (&folder_value, &document_value))?;
    }
    Ok(qml)
}
fn full_shell(
    vars: &Environment,
    assets: &Path,
    out: &Path,
    share: &Path,
    (folder_value, document_value): (&str, &str),
) -> Result<PathBuf> {
    let provider = resolve(FIXTURE_PROVIDERS, vars)?;
    let isolate = command(
        &provider,
        &[
            "isolate",
            &assets.join("shell").display().to_string(),
            &out.display().to_string(),
        ],
        vars,
    )?;
    let _: Value = serde_json::from_str(&isolate)?;
    let qml = assets.join("shell/shell.qml");
    let original = fs::read_to_string(&qml)?;
    let head = original
        .rsplit_once('}')
        .ok_or("Full shell root missing")?
        .0;
    let fragment = fs::read_to_string(share.join("full-shell.fragment.qml"))?
        .replace("@FOLDER@", folder_value)
        .replace("@DOCUMENT@", document_value);
    fs::write(&qml, format!("{head}{fragment}}}"))?;
    Ok(qml)
}
