use super::{
    Output, Path, PathBuf, SettingsResult, Value, fs, required_env, run_command, runtime,
    successful, symlink,
};
fn output_path(output: &Output) -> SettingsResult<PathBuf> {
    let value: Value = serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())?;
    value[0]["outputs"]["out"]
        .as_str()
        .map(PathBuf::from)
        .ok_or("Nix returned no output path".into())
}

pub(super) fn build(source: &Path) -> SettingsResult<PathBuf> {
    let builder = required_env("LUMEN_NIX_SETTINGS_BUILDER")?;
    let source = source.to_str().ok_or("Invalid Nix source path")?;
    let output = run_command(
        "nix",
        &[
            "build",
            "--file",
            &builder,
            "--argstr",
            "source",
            source,
            "--no-link",
            "--json",
        ],
        90,
    )?;
    if !output.status.success() {
        return Err(format!(
            "Nix rejected the settings; previous configuration kept.\n{}",
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .rev()
                .take(4000)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>()
        ));
    }
    output_path(&output)
}

pub(super) fn activate(bundle: &Path) -> SettingsResult<()> {
    let runtime = runtime()?;
    let root = runtime.join("gc-root");
    successful(
        "nix-store",
        &[
            "--add-root",
            root.to_str().ok_or("Invalid runtime path")?,
            "--indirect",
            "--realise",
            bundle.to_str().ok_or("Invalid bundle path")?,
        ],
        15,
    )?;
    let next = runtime.join("next");
    if next.exists() || next.is_symlink() {
        fs::remove_file(&next).map_err(|error| error.to_string())?;
    }
    symlink(bundle, &next).map_err(|error| error.to_string())?;
    fs::rename(next, runtime.join("current")).map_err(|error| error.to_string())?;
    Ok(())
}

pub(super) fn rebuild_system(_candidate: &Path) -> SettingsResult<PathBuf> {
    if run_command("pgrep", &["-x", "resize2fs"], 4)?
        .status
        .success()
    {
        return Err("Finish the active filesystem resize before rebuilding configuration.".into());
    }
    let deploy = required_env("LUMEN_NIX_SETTINGS_DEPLOY")?;
    let output = run_command(&deploy, &["build"], 3300)?;
    if !output.status.success() {
        return Err(format!(
            "NixOS rebuild failed; committed source retained.\n{}",
            String::from_utf8_lossy(&output.stdout)
                .chars()
                .rev()
                .take(4000)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>()
        ));
    }
    let value: Value = serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())?;
    value["system"]
        .as_str()
        .map(PathBuf::from)
        .ok_or("Deployment returned no system path".into())
}
