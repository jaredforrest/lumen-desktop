use super::*;

pub(super) fn install(
    opt: &Options,
    vars: &mut BTreeMap<String, String>,
    package_path: &str,
) -> Result<PathBuf> {
    let package = env::current_exe()?
        .parent()
        .ok_or("Executable parent missing")?
        .parent()
        .ok_or("Executable root missing")?
        .join(package_path);
    let fixture = package.join("settings_fixture.nu");
    let output = Command::new("nu")
        .arg(&fixture)
        .arg(&opt.output)
        .arg(vars.get("PATH").ok_or("Packaged PATH missing")?)
        .env_clear()
        .envs(&*vars)
        .output()?;
    require(
        output.status.success(),
        format!(
            "Nushell settings fixture failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    let overlay: Value = serde_json::from_slice(&output.stdout)?;
    for key in ["PATH", "LUMEN_NIX_SETTINGS_ACTIVE"] {
        vars.insert(
            key.into(),
            overlay[key]
                .as_str()
                .ok_or("Settings fixture export missing")?
                .into(),
        );
    }
    Ok(package)
}
