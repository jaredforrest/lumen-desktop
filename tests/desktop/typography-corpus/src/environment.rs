use super::*;

pub(super) fn private_environment(private: &Path) -> Environment {
    let mut values: Environment = env::vars_os().collect();
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(OsStr::new(key));
    }
    for (key, value) in [
        ("HOME", private.to_path_buf()),
        ("XDG_RUNTIME_DIR", private.to_path_buf()),
        ("XDG_CONFIG_HOME", private.join("config")),
        ("XDG_STATE_HOME", private.join("state")),
        ("XDG_CACHE_HOME", private.join("cache")),
        ("XDG_DATA_HOME", private.join("data")),
    ] {
        values.insert(key.into(), value.into_os_string());
    }
    for (key, value) in [
        ("QT_QPA_PLATFORM", "offscreen"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        values.insert(key.into(), value.into());
    }
    values
}
pub(super) fn export_environment(launcher: &Path, values: &mut Environment) -> Result<()> {
    let output = Command::new(launcher)
        .arg("--print-env0")
        .env_clear()
        .envs(values.iter())
        .output()?;
    if !output.status.success() {
        return Err("Desktop launcher did not export its environment".into());
    }
    for entry in output.stdout.split(|byte| *byte == 0) {
        if let Some(position) = entry.iter().position(|byte| *byte == b'=') {
            let key = String::from_utf8(entry[..position].to_vec())?;
            let value = String::from_utf8(entry[position + 1..].to_vec())?;
            values.insert(key.into(), value.into());
        }
    }
    values.remove(OsStr::new("QT_PLUGIN_PATH"));
    values.remove(OsStr::new("QML_IMPORT_PATH"));
    for (key, value) in [
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QPA_PLATFORM", "offscreen"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        values.insert(key.into(), value.into());
    }
    Ok(())
}
pub(super) fn installed_appearance(values: &Environment) -> Result<PathBuf> {
    let path = values
        .get(OsStr::new("PATH"))
        .ok_or("Launcher PATH is missing")?;
    for directory in env::split_paths(path) {
        let candidate = directory.join("lumen-appearance");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err("Installed Appearance command is unavailable".into())
}
pub(super) fn command_output(
    program: &Path,
    args: &[&OsStr],
    values: &Environment,
    timeout: Duration,
) -> Result<Output> {
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .envs(values.iter())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let deadline = Instant::now() + timeout;
    loop {
        if child.try_wait()?.is_some() {
            return Ok(child.wait_with_output()?);
        }
        if Instant::now() >= deadline {
            child.kill()?;
            let _ = child.wait_with_output();
            return Err(format!("Timed out: {}", program.display()).into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}
