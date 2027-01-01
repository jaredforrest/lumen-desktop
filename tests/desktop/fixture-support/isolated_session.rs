//! Single-output, software-rendered sessions for the picker and overview fixtures.
//! Callers own their private directories, system bus policy and child teardown.
use super::*;

pub(super) fn parse(data: &[u8]) -> Result<Environment> {
    let mut values = Environment::new();
    for field in std::str::from_utf8(data)?.split('\0') {
        if let Some((key, value)) = field.split_once('=') {
            values.insert(key.to_owned(), value.to_owned());
        }
    }
    Ok(values)
}

pub(super) fn disconnect(values: &mut Environment) {
    for key in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
}

pub(super) fn headless(values: &mut Environment) {
    disconnect(values);
    let settings = [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "1"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        // There is no input-method service. Use Qt's local Compose handler.
        ("QT_IM_MODULE", "compose"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ];
    values.extend(settings.map(|(key, value)| (key.to_owned(), value.to_owned())));
}

pub(super) fn launch(
    program: &Path,
    args: &[&str],
    values: &Environment,
    log: &Path,
) -> Result<Child> {
    let file = File::create(log)?;
    let mut child = Command::new(program);
    child.args(args).env_clear().envs(values).process_group(0);
    child
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(file);
    Ok(child.spawn()?)
}

pub(super) fn wait_for<T>(
    name: &str,
    label: &str,
    mut probe: impl FnMut() -> Result<Option<T>>,
) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(err) => last = err.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!(
                "{name} timed out waiting for {label}: {last}"
            )));
        }
        thread::sleep(Duration::from_millis(40));
    }
}

pub(super) fn first_file(root: &Path, prefix: &str, suffix: &str) -> Result<Option<PathBuf>> {
    for entry in fs::read_dir(root)?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(prefix) && (suffix.is_empty() || !name.ends_with(suffix)) {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}

#[test]
fn headless_uses_only_the_private_session() -> Result<()> {
    let mut values = parse(
        b"DISPLAY=:0\0SWAYSOCK=/live\0WAYLAND_DISPLAY=wayland-1\0DBUS_SESSION_BUS_ADDRESS=live\0\
        AT_SPI_BUS_ADDRESS=live\0DBUS_SYSTEM_BUS_ADDRESS=unix:path=/private\0PATH=old\0PATH=bin\0",
    )?;
    headless(&mut values);
    for key in [
        "DISPLAY",
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        assert!(!values.contains_key(key));
    }
    assert_eq!(values["DBUS_SYSTEM_BUS_ADDRESS"], "unix:path=/private");
    assert_eq!(values["QT_IM_MODULE"], "compose");
    assert_eq!(values["WLR_RENDERER"], "pixman");
    assert_eq!(values["PATH"], "bin");
    assert!(parse(b"PATH=bin\0\xff").is_err());
    Ok(())
}
