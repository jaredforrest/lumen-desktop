use super::*;
pub(super) fn runtime_environment(
    environment: impl IntoIterator<Item = (OsString, OsString)>,
) -> BTreeMap<OsString, OsString> {
    let mut values = allowed_environment(environment);
    let path = values.get(OsStr::new("PATH")).cloned().unwrap_or_default();
    let pinned = env::split_paths(&path)
        .filter(|folder| {
            folder
                .as_os_str()
                .to_string_lossy()
                .starts_with("/nix/store/")
        })
        .collect::<Vec<_>>();
    values.insert("PATH".into(), env::join_paths(pinned).unwrap_or_default());
    for (key, value) in [
        ("HOME", "/home/fixture"),
        ("USER", "fixture"),
        ("LOGNAME", "fixture"),
        ("XDG_RUNTIME_DIR", "/run/fixture"),
        ("XDG_CONFIG_HOME", "/home/fixture/.config"),
        ("XDG_DATA_HOME", "/home/fixture/.local/share"),
        ("XDG_STATE_HOME", "/home/fixture/.local/state"),
        ("XDG_CACHE_HOME", "/home/fixture/.cache"),
        ("XDG_DATA_DIRS", "/nonexistent"),
        (
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/run/fixture/inert-session",
        ),
        (
            "DBUS_SYSTEM_BUS_ADDRESS",
            "unix:path=/run/fixture/inert-system",
        ),
        ("PULSE_SERVER", "unix:/run/fixture/inert-audio"),
        ("PIPEWIRE_REMOTE", "inert-pipewire"),
        ("GTK_A11Y", "none"),
        ("NO_AT_BRIDGE", "1"),
        ("PYTHONWARNINGS", "error"),
    ] {
        values.insert(key.into(), value.into());
    }
    values
}

fn allowed_environment(
    environment: impl IntoIterator<Item = (OsString, OsString)>,
) -> BTreeMap<OsString, OsString> {
    let mut values = BTreeMap::new();
    for (key, value) in environment {
        let name = key.to_string_lossy();
        if name.starts_with("QT_")
            || name.starts_with("QML")
            || matches!(
                name.as_ref(),
                "PATH"
                    | "GLOBAL_MENU_PYTHON"
                    | "LOCALE_ARCHIVE"
                    | "TZDIR"
                    | "LANG"
                    | "LC_ALL"
                    | "GI_TYPELIB_PATH"
                    | "GIO_EXTRA_MODULES"
                    | "LD_LIBRARY_PATH"
                    | "FONTCONFIG_FILE"
                    | "FONTCONFIG_PATH"
            )
        {
            values.insert(key, value);
        }
    }
    values
}
pub(super) fn write_etc(root: &Path, ssh: bool) -> Result<()> {
    let uid = real_uid();
    // SAFETY: getgid reads the real group ID without pointer arguments.
    let gid = unsafe { libc::getgid() };
    for (name, content) in [
        (
            "passwd",
            if ssh {
                let shell = env!("LUMEN_PRIVATE_SSH_SHELL");
                format!(
                    "fixture:x:{uid}:{gid}:Disposable fixture:/home/fixture:{shell}\nsshd:x:{uid}:{gid}:Private \
                        transport:/home/fixture:{shell}\n"
                )
            } else {
                format!("fixture:x:{uid}:{gid}:Disposable fixture:/home/fixture:/bin/sh\n")
            },
        ),
        ("group", format!("fixture:x:{gid}:\n")),
        (
            "hosts",
            "127.0.0.1 localhost fixture.test\n::1 localhost\n".into(),
        ),
        (
            "nsswitch.conf",
            "passwd: files\ngroup: files\nhosts: files\n".into(),
        ),
        ("resolv.conf", String::new()),
        ("machine-id", "0123456789abcdef0123456789abcdef\n".into()),
    ] {
        fs::write(root.join(name), content)?;
    }
    if ssh {
        fs::write(root.join("shadow"), "fixture:*:20000:0:99999:7:::\n")?;
    }
    Ok(())
}
