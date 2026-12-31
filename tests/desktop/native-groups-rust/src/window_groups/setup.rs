use super::*;

pub(super) fn environment(
    opt: &Options,
) -> Result<(PrivateRoot, PathBuf, BTreeMap<String, String>)> {
    let root = PrivateRoot::new()?;
    let runtime = root.0.join("runtime");
    fs::create_dir(&runtime)?;
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))?;
    let mut vars: BTreeMap<String, String> = env::vars().collect();
    vars.insert("HOME".into(), text(&root.0));
    vars.insert("XDG_RUNTIME_DIR".into(), text(&runtime));
    for name in [
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
    ] {
        let dir = root.0.join(name);
        fs::create_dir(&dir)?;
        vars.insert(name.into(), text(&dir));
    }
    for name in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(name);
    }
    for (name, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
        ("WLR_RENDERER", if opt.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if opt.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
    ] {
        vars.insert(name.into(), value.into());
    }
    vars.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}", runtime.join("no-system-bus").display()),
    );
    Ok((root, runtime, vars))
}

pub(super) fn private_bus(runtime: &std::path::Path, ctx: &mut Context) -> Result<()> {
    let config = ctx.root.0.join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            runtime.display()
        ),
    )?;
    let log = File::create(ctx.opt.output.join("bus.log"))?;
    let mut bus = Command::new("dbus-daemon")
        .args([
            "--nofork",
            "--print-address=1",
            &format!("--config-file={}", config.display()),
        ])
        .env_clear()
        .envs(&ctx.vars)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(log))
        .process_group(0)
        .spawn()?;
    let address = BufReader::new(bus.stdout.take().ok_or("Private bus stdout missing")?)
        .lines()
        .next()
        .ok_or("Private bus address missing")??;
    ensure(address.starts_with("unix:"), "Private bus address invalid")?;
    ctx.procs.push(Managed(bus));
    ctx.vars.insert("DBUS_SESSION_BUS_ADDRESS".into(), address);
    Ok(())
}

pub(super) fn compositor(runtime: &std::path::Path, ctx: &mut Context) -> Result<()> {
    let config = ctx.root.0.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 800x600\nxwayland disable\nseat seat0 fallback true\n",
    )?;
    let sway = ctx.opt.sway.clone();
    ctx.launch(
        &sway,
        &["--unsupported-gpu", "-c", &text(&config)],
        "sway.log",
        false,
    )?;
    ctx.vars.insert(
        "SWAYSOCK".into(),
        text(&wait("private compositor", || {
            first(runtime, "sway-ipc", ".lock")
        })?),
    );
    ctx.vars.insert(
        "WAYLAND_DISPLAY".into(),
        wait("private Wayland display", || {
            Ok(first(runtime, "wayland-", ".lock")?
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned()))
        })?,
    );
    Ok(())
}
