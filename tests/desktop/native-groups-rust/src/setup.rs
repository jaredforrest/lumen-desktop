use super::*;

pub(super) fn environment(
    opt: &Options,
) -> Result<(PrivateRoot, PathBuf, BTreeMap<String, String>)> {
    let root = PrivateRoot::new()?;
    let runtime = root.0.join("runtime");
    fs::create_dir(&runtime)?;
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))?;
    let mut vars = launcher_env(&opt.launcher)?;
    for name in [
        "HOME",
        "XDG_RUNTIME_DIR",
        "XDG_STATE_HOME",
        "XDG_DATA_HOME",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
    ] {
        let path = if name == "HOME" {
            root.0.join("home")
        } else if name == "XDG_RUNTIME_DIR" {
            runtime.clone()
        } else {
            root.0.join(name)
        };
        fs::create_dir_all(&path)?;
        vars.insert(name.into(), text(&path));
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
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_IM_MODULE", "compose"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
    ] {
        vars.insert(name.into(), value.into());
    }
    Ok((root, runtime, vars))
}

pub(super) fn private_bus(runtime: &std::path::Path, ctx: &mut Context) -> Result<()> {
    let busconf = ctx.root.0.join("bus.conf");
    fs::write(
        &busconf,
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
            &format!("--config-file={}", busconf.display()),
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
    ensure(
        address.starts_with("unix:"),
        "Private bus did not publish an address",
    )?;
    ctx.procs.push(Managed(bus));
    ctx.vars.insert("DBUS_SESSION_BUS_ADDRESS".into(), address);
    Ok(())
}

pub(super) fn compositor(ctx: &mut Context) -> Result<()> {
    let shortcut = format!(
        "quickshell -p {} ipc call groupAudit beginFocused",
        ctx.qml.display()
    );
    let config = ctx.root.0.join("sway.conf");
    fs::write(
        &config,
        format!(
            "output HEADLESS-1 resolution 1200x800 position 0 0\noutput HEADLESS-2 resolution 1000x800 position 1200 \
                0\nseat seat0 fallback true\nfocus_follows_mouse no\nxwayland disable\nfor_window [all] floating \
                enable, border pixel 0\nbindsym Mod4+Control+g exec {shortcut}\n"
        ),
    )?;
    let sway = ctx.opt.sway.clone();
    let config_path = text(&config);
    let mut compositor_args = vec!["--unsupported-gpu", "-c", &config_path];
    if matches!(
        ctx.opt.scenario.as_str(),
        "presentation"
            | "desktop-transfer"
            | "desktop-transfer-unsupported"
            | "desktop-transfer-layer"
    ) {
        compositor_args.push("-d");
    }
    ctx.launch(&sway, &compositor_args, "sway.log", false)?;
    Ok(())
}

pub(super) fn connect(runtime: &std::path::Path, ctx: &mut Context) -> Result<()> {
    ctx.vars.insert(
        "SWAYSOCK".into(),
        text(&wait("private compositor socket", || {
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

pub(super) fn clients(ctx: &mut Context) -> Result<()> {
    ctx.launch(Path::new("wtype"), &["-s", "60000"], "keyboard.log", false)?;
    ctx.sway(
        "focus output HEADLESS-1; workspace 1; move workspace to output HEADLESS-1",
        true,
    )?;
    let client = ctx.opt.client.clone();
    ctx.launch(&client, &[], "client.log", true)?;
    ctx.captured = wait("four native relationship windows", || {
        let windows = (0..4).map(|n| ctx.window(n)).collect::<Result<Vec<_>>>()?;
        Ok(windows.into_iter().collect::<Option<Vec<_>>>())
    })?;
    ctx.sway(
        &format!(
            "[con_id={}] move container to workspace 3",
            ctx.captured[3]["id"]
        ),
        true,
    )?;
    ctx.sway("workspace 3; move workspace to output HEADLESS-2", true)?;
    ctx.sway("focus output HEADLESS-1; workspace 1", true)?;
    Ok(())
}
