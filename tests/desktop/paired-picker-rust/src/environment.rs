use super::*;
pub(super) fn program(name: &str, values: &BTreeMap<String, String>) -> Result<PathBuf> {
    let path = values.get("PATH").ok_or("Pinned PATH is missing")?;
    for folder in env::split_paths(path) {
        let candidate = folder.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(fail(format!("{name} is unavailable in pinned PATH")))
}
fn private_base(root: &Path) -> BTreeMap<String, String> {
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    isolated::disconnect(&mut values);
    values.insert("HOME".into(), root.display().to_string());
    values.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    for key in ["CONFIG", "STATE", "DATA", "CACHE"] {
        values.insert(
            format!("XDG_{key}_HOME"),
            root.join(key.to_lowercase()).display().to_string(),
        );
    }
    values.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/absent-system", root.display()),
    );
    values
}
fn launcher_environment(
    launcher: &Path,
    base: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let output = Command::new(launcher)
        .arg("--print-env0")
        .env_clear()
        .envs(base)
        .output()?;
    require(
        output.status.success(),
        "Installed launcher environment failed",
    )?;
    isolated::parse(&output.stdout)
}
pub(super) fn environment(launcher: &Path, root: &Path) -> Result<BTreeMap<String, String>> {
    let base = private_base(root);
    let mut values = launcher_environment(launcher, &base)?;
    for key in [
        "HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
        "DBUS_SYSTEM_BUS_ADDRESS",
    ] {
        values.insert(key.into(), base[key].clone());
    }
    isolated::headless(&mut values);
    Ok(values)
}
