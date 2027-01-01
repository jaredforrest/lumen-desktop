use super::*;
#[derive(Default)]
struct Parsed {
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    lock: Option<PathBuf>,
    output: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
pub(super) fn options() -> Result<Options> {
    let mut parsed = Parsed::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--sway") => {
                parsed.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway path")?))
            }
            Some("--pointer") => {
                parsed.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer path")?))
            }
            Some("--keyboard") => {
                parsed.keyboard = Some(PathBuf::from(args.next().ok_or("Missing keyboard path")?))
            }
            Some("--lock") => {
                parsed.lock = Some(PathBuf::from(args.next().ok_or("Missing lock path")?))
            }
            Some("--output") => {
                parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output path")?))
            }
            Some("--effects") => parsed.effects = true,
            Some("--inside") => parsed.inside = true,
            _ => return Err(fail("Unknown hot-corners fixture option")),
        }
    }
    resolve_options(parsed)
}
fn resolve_options(parsed: Parsed) -> Result<Options> {
    let Parsed {
        sway,
        pointer,
        keyboard,
        lock,
        output,
        effects,
        inside,
    } = parsed;
    Ok(Options {
        sway: sway.ok_or("--sway required")?,
        pointer: pointer.ok_or("--pointer required")?,
        keyboard: keyboard.ok_or("--keyboard required")?,
        lock: lock.ok_or("--lock required")?,
        output: output.ok_or("--output required")?,
        effects,
        inside,
    })
}

fn private_environment(root: &Path, effects: bool) -> BTreeMap<String, String> {
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    for name in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
        "DBUS_SESSION_BUS_ADDRESS",
    ] {
        values.remove(name);
    }
    values.insert("HOME".into(), root.display().to_string());
    values.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    values.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", root.display()),
    );
    for name in ["CONFIG", "STATE", "DATA", "CACHE"] {
        values.insert(
            format!("XDG_{name}_HOME"),
            root.join(name.to_lowercase()).display().to_string(),
        );
    }
    for (name, value) in [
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
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        values.insert(name.into(), value.into());
    }
    values
}
pub(super) fn outer(options: &Options) -> Result<()> {
    fs::create_dir(&options.output)?;
    let output = fs::canonicalize(&options.output)?;
    let private = tempfile::tempdir()?;
    fs::set_permissions(private.path(), fs::Permissions::from_mode(0o700))?;
    let config = private.path().join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            private.path().display()
        ),
    )?;
    let mut command = Command::new("timeout");
    command
        .arg("85s")
        .arg("dbus-run-session")
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .arg("--inside");
    command
        .arg("--sway")
        .arg(&options.sway)
        .arg("--pointer")
        .arg(&options.pointer)
        .arg("--keyboard")
        .arg(&options.keyboard)
        .arg("--lock")
        .arg(&options.lock);
    command
        .arg("--output")
        .arg(output)
        .env_clear()
        .envs(private_environment(private.path(), options.effects));
    if options.effects {
        command.arg("--effects");
    }
    let status = command.status()?;
    require(
        status.success(),
        &format!("Private hot-corners fixture exited {status}"),
    )
}
