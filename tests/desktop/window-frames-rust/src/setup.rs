use super::*;

pub(super) fn environment(
    options: &Options,
    out: &std::path::Path,
) -> Result<BTreeMap<String, String>> {
    let mut env = env::vars().collect::<BTreeMap<_, _>>();
    for (key, value) in [
        ("GSETTINGS_BACKEND", "keyfile"),
        ("GTK_THEME", "WhiteSur-Light"),
        ("WLR_BACKENDS", "headless"),
        (
            "WLR_RENDERER",
            if options.effects { "gles2" } else { "pixman" },
        ),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if options.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("GDK_BACKEND", "wayland"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        env.insert(key.into(), value.into());
    }
    for key in ["SWAYSOCK", "WAYLAND_DISPLAY", "DISPLAY"] {
        env.remove(key);
    }
    for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
        env.insert(
            format!("XDG_{key}_HOME"),
            s(&out.join(format!("test-{}", key.to_lowercase()))),
        );
    }
    Ok(env)
}

pub(super) fn appearance(
    options: &Options,
    out: &std::path::Path,
    env: &mut BTreeMap<String, String>,
) -> Result<()> {
    if let Some(launcher) = &options.launcher {
        env.extend(env0(&s(launcher), env)?);
        for (key, value) in [
            ("QT_ACCESSIBILITY", "0"),
            ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
            ("NO_AT_BRIDGE", "1"),
            ("GTK_A11Y", "none"),
            ("QT_QUICK_BACKEND", "software"),
            ("QT_QPA_PLATFORMTHEME", "generic"),
        ] {
            env.insert(key.into(), value.into());
        }
    }
    let appearance = which(
        "lumen-appearance",
        env.get("PATH").map(String::as_str).unwrap_or(""),
    )?;
    env.extend(env0(&s(&appearance), env)?);
    let settings = PathBuf::from(&env["XDG_CONFIG_HOME"]).join("gtk-3.0/settings.ini");
    fs::create_dir_all(settings.parent().unwrap())?;
    fs::write(
        &settings,
        "[Settings]\ngtk-decoration-layout=:\ngtk-theme-name=WhiteSur-Light\n",
    )?;
    let profile = out.join("dconf-profile");
    fs::write(&profile, "user-db:frame-test\n")?;
    env.insert("DCONF_PROFILE".into(), s(&profile));
    Ok(())
}

pub(super) fn configuration(options: &Options, out: &std::path::Path) -> Result<()> {
    let mut config = String::from(
        "title_align center\nfont Interlude Variable Medium 10\noutput * resolution 1280x900\ndefault_border normal \
            1\ndefault_floating_border normal 1\nclient.focused #b8b8bd #f5f5f7 #202024 #b8b8bd #b8b8bd\nfor_window \
            [all] border normal 1\n",
    );
    if options.effects {
        config.push_str("corner_radius 12\nshadows enable\nshadow_blur_radius 24\nshadow_color \
            #00000050\nanimation_duration_ms 0\n");
    }
    fs::write(out.join("test.conf"), config)?;
    Ok(())
}

fn env0(program: &str, env: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>> {
    let bytes = output(program, &["--print-env0"], env)?;
    Ok(bytes
        .split(|v| *v == 0)
        .filter_map(|part| {
            part.iter().position(|v| *v == b'=').map(|at| {
                (
                    String::from_utf8_lossy(&part[..at]).into_owned(),
                    String::from_utf8_lossy(&part[at + 1..]).into_owned(),
                )
            })
        })
        .collect())
}

fn which(name: &str, path: &str) -> Result<PathBuf> {
    for folder in env::split_paths(path) {
        let candidate = folder.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(fail(format!("{name} missing from pinned PATH")))
}
