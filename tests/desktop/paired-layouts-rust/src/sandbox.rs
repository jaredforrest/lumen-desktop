use super::*;

pub(super) fn prepare(options: &Options) -> Result<(PathBuf, tempfile::TempDir, PathBuf)> {
    require(!options.output.exists(), "Fresh output directory required")?;
    fs::create_dir_all(&options.output)?;
    let output = fs::canonicalize(&options.output)?;
    let private = tempfile::Builder::new().prefix("lumen-pair-").tempdir()?;
    fs::set_permissions(private.path(), fs::Permissions::from_mode(0o700))?;
    for key in ["config", "state", "cache", "data"] {
        fs::create_dir(private.path().join(key))?;
    }
    let config = private.path().join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            private.path().display()
        ),
    )?;
    Ok((output, private, config))
}

fn environment(root: &Path, effects: bool) -> BTreeMap<String, String> {
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    for key in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
    values.insert("HOME".into(), root.display().to_string());
    values.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    for (key, dir) in [
        ("CONFIG", "config"),
        ("STATE", "state"),
        ("CACHE", "cache"),
        ("DATA", "data"),
    ] {
        values.insert(
            format!("XDG_{key}_HOME"),
            root.join(dir).display().to_string(),
        );
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
        ("WLR_RENDERER", if effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        values.insert(key.into(), value.into());
    }
    values.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/absent-system", root.display()),
    );
    values
}
pub(super) fn outer(options: &Options) -> Result<()> {
    let (output, private, config) = prepare(options)?;
    let values = environment(private.path(), options.effects);
    let keyboard = if options.keyboard == Path::new("wtype") {
        program("wtype", &values)?
    } else {
        fs::canonicalize(&options.keyboard)?
    };
    let mut command = Command::new(program("timeout", &values)?);
    command
        .arg("120s")
        .arg(program("dbus-run-session", &values)?)
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?);
    command
        .arg("--sway")
        .arg(fs::canonicalize(&options.sway)?)
        .arg("--pointer")
        .arg(fs::canonicalize(&options.pointer)?)
        .arg("--keyboard")
        .arg(keyboard);
    command
        .arg("--constraint-client")
        .arg(fs::canonicalize(&options.constraint)?)
        .arg("--state-bin")
        .arg(fs::canonicalize(&options.state)?)
        .arg("--output")
        .arg(output)
        .arg("--private")
        .arg(private.path());
    command.env_clear().envs(values);
    if options.effects {
        command.arg("--effects");
    }
    if options.divider_only {
        command.arg("--divider-only");
    }
    if options.scratchpad_only {
        command.arg("--scratchpad-only");
    }
    let status = command.status()?;
    require(
        status.success(),
        format!("Private paired-layouts fixture exited {status}"),
    )
}
