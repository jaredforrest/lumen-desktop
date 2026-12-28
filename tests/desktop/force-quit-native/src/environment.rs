use super::*;
pub(super) fn environment(
    root: &Path,
    runtime: &tempfile::TempDir,
) -> Result<BTreeMap<String, String>> {
    let mut envs = env::vars().collect::<BTreeMap<_, _>>();
    for name in [
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DISPLAY",
        "AT_SPI_BUS_ADDRESS",
    ] {
        envs.remove(name);
    }
    for (name, value) in [
        ("HOME", root.join("home").display().to_string()),
        ("XDG_RUNTIME_DIR", runtime.path().display().to_string()),
        ("WLR_BACKENDS", "headless".into()),
        ("WLR_RENDERER", "pixman".into()),
        ("WLR_LIBINPUT_NO_DEVICES", "1".into()),
        ("QT_QPA_PLATFORM", "wayland".into()),
        ("QT_QUICK_BACKEND", "software".into()),
        ("QT_QPA_PLATFORMTHEME", String::new()),
        ("QT_ACCESSIBILITY", "0".into()),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0".into()),
        ("NO_AT_BRIDGE", "1".into()),
        ("GTK_A11Y", "none".into()),
        (
            "LUMEN_FORCE_QUIT_CALLS",
            root.join("requests.jsonl").display().to_string(),
        ),
    ] {
        envs.insert(name.into(), value);
    }
    for name in ["CONFIG", "CACHE", "STATE", "DATA"] {
        let path = root.join(name.to_lowercase());
        fs::create_dir(&path)?;
        envs.insert(format!("XDG_{name}_HOME"), path.display().to_string());
    }
    fs::create_dir(root.join("home"))?;
    let executable = env::current_exe()?;
    let peer = executable.with_file_name("lumen-application-control");
    if !peer.is_file() {
        return Err(fail("Pinned Rust Force Quit peer missing"));
    }
    envs.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            peer.parent().ok_or("Missing peer directory")?.display(),
            envs.get("PATH").cloned().unwrap_or_default()
        ),
    );
    Ok(envs)
}
