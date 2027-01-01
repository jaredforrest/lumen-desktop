use super::*;

pub(super) fn options() -> Result<Options> {
    let mut sway = None;
    let mut client = None;
    let mut output = None;
    let mut effects = false;
    let mut inside = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--sway") => sway = Some(PathBuf::from(args.next().ok_or("Missing Sway path")?)),
            Some("--client") => {
                client = Some(PathBuf::from(args.next().ok_or("Missing client path")?))
            }
            Some("--output") => {
                output = Some(PathBuf::from(args.next().ok_or("Missing output path")?))
            }
            Some("--effects") => effects = true,
            Some("--inside") => inside = true,
            _ => return Err(fail("Unknown dialog lifetime fixture option")),
        }
    }
    Ok(Options {
        sway: sway.ok_or("--sway is required")?,
        client: client.ok_or("--client is required")?,
        output: output.ok_or("--output is required")?,
        effects,
        inside,
    })
}
fn environment(private: &Path, runtime: &Path, effects: bool) -> BTreeMap<String, String> {
    let mut envs = env::vars().collect::<BTreeMap<_, _>>();
    for name in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        envs.remove(name);
    }
    envs.insert("HOME".into(), private.display().to_string());
    envs.insert("XDG_RUNTIME_DIR".into(), runtime.display().to_string());
    envs.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", runtime.display()),
    );
    envs.insert("WLR_BACKENDS".into(), "headless".into());
    envs.insert("WLR_HEADLESS_OUTPUTS".into(), "1".into());
    envs.insert(
        "WLR_RENDERER".into(),
        if effects { "gles2" } else { "pixman" }.into(),
    );
    envs.insert(
        "WLR_RENDERER_FORCE_SOFTWARE".into(),
        if effects { "1" } else { "0" }.into(),
    );
    envs.insert("WLR_RENDERER_ALLOW_SOFTWARE".into(), "1".into());
    envs.insert("LIBGL_ALWAYS_SOFTWARE".into(), "1".into());
    envs.insert("WLR_LIBINPUT_NO_DEVICES".into(), "1".into());
    envs
}
pub(super) fn outer(options: &Options) -> Result<()> {
    fs::create_dir(&options.output)?;
    let output = fs::canonicalize(&options.output)?;
    let private = tempfile::tempdir()?;
    let runtime = private.path().join("runtime");
    fs::create_dir(&runtime)?;
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))?;
    let config = private.path().join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            runtime.display()
        ),
    )?;
    let mut command = Command::new("timeout");
    command
        .arg("70s")
        .arg("dbus-run-session")
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?);
    command
        .arg("--inside")
        .arg("--sway")
        .arg(&options.sway)
        .arg("--client")
        .arg(&options.client)
        .arg("--output")
        .arg(output);
    command
        .env_clear()
        .envs(environment(private.path(), &runtime, options.effects));
    if options.effects {
        command.arg("--effects");
    }
    let status = command.status()?;
    require(
        status.success(),
        &format!("Private dialog lifetime exited {status}"),
    )
}
