use super::*;

pub(super) fn private_environment(root: &Path) -> BTreeMap<String, String> {
    let mut environment = env::vars().collect::<BTreeMap<_, _>>();
    environment.insert("HOME".into(), root.display().to_string());
    environment.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    for name in ["CONFIG", "STATE", "CACHE", "DATA"] {
        environment.insert(
            format!("XDG_{name}_HOME"),
            root.join(name.to_lowercase()).display().to_string(),
        );
    }
    for name in [
        "DBUS_SESSION_BUS_ADDRESS",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        environment.remove(name);
    }
    environment
}
pub(super) fn shell_environment(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let output = Command::new(launcher).arg("--print-env0").output()?;
    if !output.status.success() {
        return Err(fail("Shell launcher did not export fixture environment"));
    }
    let mut environment = BTreeMap::new();
    for item in output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|item| !item.is_empty())
    {
        let split = item
            .iter()
            .position(|byte| *byte == b'=')
            .ok_or("Invalid launcher environment")?;
        environment.insert(
            String::from_utf8(item[..split].to_vec())?,
            String::from_utf8(item[split + 1..].to_vec())?,
        );
    }
    for (name, value) in [
        ("QT_QPA_PLATFORM", "offscreen"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        environment.insert(name.into(), value.into());
    }
    Ok(environment)
}
