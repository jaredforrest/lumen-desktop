use super::*;
pub(super) fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        let kind = fs::symlink_metadata(&from)?.file_type();
        if kind.is_dir() {
            copy_tree(&from, &to)?;
        } else if kind.is_symlink() {
            symlink(fs::read_link(&from)?, &to)?;
        } else if kind.is_file() {
            fs::copy(&from, &to)?;
            let mut perms = fs::metadata(&to)?.permissions();
            perms.set_mode(perms.mode() | 0o200);
            fs::set_permissions(&to, perms)?;
        }
    }
    Ok(())
}
pub(super) fn launcher_env(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let output = Command::new(launcher).arg("--print-env0").output()?;
    need(output.status.success(), "Launcher environment unavailable")?;
    let mut vars = BTreeMap::new();
    for part in output.stdout.split(|byte| *byte == 0) {
        if let Some((key, value)) = std::str::from_utf8(part)?.split_once('=') {
            vars.insert(key.into(), value.into());
        }
    }
    Ok(vars)
}
pub(super) fn environment(
    output: &Path,
    vars: BTreeMap<String, String>,
    font_config: &Path,
    runtime: &Path,
    palette: &Value,
) -> Result<BTreeMap<String, String>> {
    let home = output.join("home");
    fs::create_dir(&home)?;
    let mut environment = env::vars().collect::<BTreeMap<_, _>>();
    environment.extend(vars);
    for key in [
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        environment.remove(key);
    }
    configure_provider(output, &mut environment)?;
    for (key, value) in [
        ("HOME", home.display().to_string()),
        ("XDG_RUNTIME_DIR", runtime.display().to_string()),
        ("FONTCONFIG_FILE", font_config.display().to_string()),
        ("QT_QPA_PLATFORM", "offscreen".into()),
        ("QT_QPA_PLATFORMTHEME", "generic".into()),
        ("QT_QUICK_BACKEND", "software".into()),
        ("QT_ACCESSIBILITY", "0".into()),
        ("NO_AT_BRIDGE", "1".into()),
        ("GTK_A11Y", "none".into()),
    ] {
        environment.insert(key.into(), value);
    }
    for name in ["CONFIG", "CACHE", "STATE", "DATA"] {
        let dir = output.join(name.to_lowercase());
        fs::create_dir(&dir)?;
        environment.insert(format!("XDG_{name}_HOME"), dir.display().to_string());
    }
    let state = output.join("state/lumen-desktop");
    fs::create_dir_all(&state)?;
    fs::write(
        state.join("appearance.json"),
        serde_json::to_vec(
            &json!({"font":palette["font"],"palette":palette["light"],"preferences":{"reduceMotion":true}}),
        )?,
    )?;
    Ok(environment)
}
pub(super) fn render(
    output: &Path,
    qml: &Path,
    environment: BTreeMap<String, String>,
    private_runtime: &private_runtime::PrivateRuntime,
) -> Result<(String, usize)> {
    let log = output.join("qt.log");
    let file = File::create(&log)?;
    let mut child = Command::new("dbus-run-session")
        .args([
            "--",
            "quickshell",
            "-p",
            qml.to_str().ok_or("fixture path")?,
        ])
        .env_clear()
        .envs(&environment)
        .process_group(0)
        .stdout(Stdio::from(file.try_clone()?))
        .stderr(Stdio::from(file))
        .spawn()?;
    let end = Instant::now() + Duration::from_secs(TIMEOUT);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() > end {
            terminate(&mut child)?;
            return Err(TIMEOUT_ERROR.into());
        }
        thread::sleep(Duration::from_millis(30));
    };
    let text = fs::read_to_string(&log)?;
    let runtime_ipc_bytes = private_runtime.verify_log(&text)?;
    need(
        status.success() && !text.contains(FAILURE),
        format!("{LABEL} QML failed: {text}"),
    )?;
    for marker in [
        "WARN",
        "ReferenceError:",
        "TypeError:",
        "Binding loop",
        "Failed to start IPC",
    ] {
        need(
            !text.contains(marker),
            format!("{LABEL} QML warning: {marker}"),
        )?;
    }
    Ok((text, runtime_ipc_bytes))
}

fn terminate(child: &mut std::process::Child) -> Result<()> {
    let group = i32::try_from(child.id())?;
    need(group > 1, "Invalid offscreen group")?;
    // SAFETY: This process_group(0) leader is unreaped at timeout, so its
    // private group ID cannot have been recycled.
    if unsafe { libc::killpg(group, libc::SIGKILL) } != 0 {
        child.kill()?;
    }
    child.wait()?;
    Ok(())
}
