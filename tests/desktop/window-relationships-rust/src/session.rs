use super::*;
#[derive(Default)]
struct Parsed {
    sway: Option<PathBuf>,
    client: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    state: Option<PathBuf>,
    output: Option<PathBuf>,
    private: Option<PathBuf>,
    effects: bool,
}
pub(super) fn options() -> Result<Options> {
    let mut parsed = Parsed::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--sway") => parsed.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--client") => {
                parsed.client = Some(PathBuf::from(args.next().ok_or("Missing client")?))
            }
            Some("--keyboard") => {
                parsed.keyboard = Some(PathBuf::from(args.next().ok_or("Missing keyboard")?))
            }
            Some("--state-bin") => {
                parsed.state = Some(PathBuf::from(
                    args.next().ok_or("Missing desktop-state command")?,
                ))
            }
            Some("--output") => {
                parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--private") => {
                parsed.private = Some(PathBuf::from(args.next().ok_or("Missing private runtime")?))
            }
            Some("--effects") => parsed.effects = true,
            _ => return Err(fail("Unknown window relationships option")),
        }
    }
    resolve(parsed)
}
fn resolve(parsed: Parsed) -> Result<Options> {
    let Parsed {
        sway,
        client,
        keyboard,
        state,
        output,
        private,
        effects,
    } = parsed;
    Ok(Options {
        sway: sway.ok_or("--sway required")?,
        client: client.ok_or("--client required")?,
        keyboard: keyboard.ok_or("--keyboard required")?,
        state: state.ok_or("--state-bin required")?,
        output: output.ok_or("--output required")?,
        private,
        effects,
    })
}
fn program(name: &str, values: &BTreeMap<String, String>) -> Result<PathBuf> {
    let path = values.get("PATH").ok_or("Pinned PATH missing")?;
    for folder in env::split_paths(path) {
        let candidate = folder.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(fail(format!("{name} unavailable in pinned PATH")))
}
fn environment(root: &Path, effects: bool) -> BTreeMap<String, String> {
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    for key in [
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
    values.insert("HOME".into(), root.display().to_string());
    values.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    for key in ["CONFIG", "STATE", "DATA", "CACHE"] {
        values.insert(
            format!("XDG_{key}_HOME"),
            root.join(key.to_lowercase()).display().to_string(),
        );
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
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
    require(!options.output.exists(), "Fresh output directory required")?;
    fs::create_dir_all(&options.output)?;
    let output = fs::canonicalize(&options.output)?;
    let (private, config) = private_bus()?;
    let mut command = command(&private, &config, options, &output)?;
    let status = command.status()?;
    require(
        status.success(),
        format!("Private window relationships fixture exited {status}"),
    )
}
fn private_bus() -> Result<(tempfile::TempDir, PathBuf)> {
    let private = tempfile::Builder::new()
        .prefix("lumen-window-relations-")
        .tempdir()?;
    fs::set_permissions(private.path(), fs::Permissions::from_mode(0o700))?;
    for key in ["config", "state", "data", "cache"] {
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
    Ok((private, config))
}
fn command(
    private: &tempfile::TempDir,
    config: &Path,
    options: &Options,
    output: &Path,
) -> Result<Command> {
    let values = environment(private.path(), options.effects);
    let keyboard = if options.keyboard == Path::new("wtype") {
        program("wtype", &values)?
    } else {
        fs::canonicalize(&options.keyboard)?
    };
    let mut command = Command::new(program("timeout", &values)?);
    command
        .arg("90s")
        .arg(program("dbus-run-session", &values)?)
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?);
    command
        .arg("--sway")
        .arg(fs::canonicalize(&options.sway)?)
        .arg("--client")
        .arg(fs::canonicalize(&options.client)?)
        .arg("--keyboard")
        .arg(keyboard);
    command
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
    Ok(command)
}
