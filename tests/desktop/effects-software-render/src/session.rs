use super::*;

pub(super) fn preflight(args: &Args) -> Result<()> {
    fs::create_dir(&args.output)?;
    if OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/udmabuf")
        .is_err()
    {
        return Err(
            "Software FX requires a readable/writable /dev/udmabuf allocator; see CONTRIBUTING.md"
                .into(),
        );
    }
    if args.require_no_drm && !no_render_devices()? {
        return Err("Render devices must be hidden before starting this fixture".into());
    }
    Ok(())
}

pub(super) fn bus(
    args: &Args,
    private: &tempfile::TempDir,
    env: &mut Environment,
    processes: &mut Processes,
) -> Result<()> {
    let bus_config = args.output.join("bus.conf");
    fs::write(
        &bus_config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            private.path().display()
        ),
    )?;
    let bus_log = File::create(args.output.join("bus.log"))?;
    let bus = Command::new("dbus-daemon")
        .arg("--nofork")
        .arg("--print-address=1")
        .arg(format!("--config-file={}", bus_config.display()))
        .env_clear()
        .envs(env.iter())
        .stdout(Stdio::piped())
        .stderr(bus_log)
        .process_group(0)
        .spawn()?;
    processes.0.push(bus);
    let address = {
        let stdout = processes
            .0
            .last_mut()
            .ok_or("Missing private bus process")?
            .stdout
            .take()
            .ok_or("Missing private bus address pipe")?;
        let (sender, receiver) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            let result = BufReader::new(stdout).read_line(&mut line).map(|_| line);
            let _ = sender.send(result);
        });
        receiver.recv_timeout(Duration::from_secs(5))??
    };
    if !address.starts_with("unix:") {
        return Err("Private bus did not publish an address".into());
    }
    env.insert("DBUS_SESSION_BUS_ADDRESS".into(), address.trim().into());
    Ok(())
}

pub(super) fn compositor(
    args: &Args,
    private: &tempfile::TempDir,
    env: &mut Environment,
    processes: &mut Processes,
) -> Result<(PathBuf, &'static str)> {
    let conf = args.output.join("sway.conf");
    let initial = "output HEADLESS-1 resolution 800x600\noutput HEADLESS-1 bg #000000 solid_color\nxwayland \
        disable\ndefault_border none\ncorner_radius 0\nshadows disable\nanimation_duration_ms 0\nfor_window \
        [title=\"^FX Pixel Fixture$\"] floating enable, resize set 400 300, move position 200 150\n";
    fs::write(&conf, initial)?;
    launch(
        Command::new(&args.sway)
            .args(["--unsupported-gpu", "-d", "-c"])
            .arg(&conf),
        &args.output,
        "sway.log",
        env,
        processes,
    )?;
    let sock = wait(|| socket(private.path(), "sway-ipc"), &args.output)?;
    env.insert("SWAYSOCK".into(), sock.into_os_string());
    let wayland = wait(|| socket(private.path(), "wayland-"), &args.output)?;
    env.insert(
        "WAYLAND_DISPLAY".into(),
        wayland
            .file_name()
            .ok_or("Wayland socket has no filename")?
            .to_os_string(),
    );
    Ok((conf, initial))
}

pub(super) fn open_window(
    args: &Args,
    env: &Environment,
    processes: &mut Processes,
) -> Result<PathBuf> {
    let swaymsg = args
        .sway
        .parent()
        .ok_or("Sway has no parent directory")?
        .join("swaymsg");
    launch(
        Command::new("foot").args([
            "--title=FX Pixel Fixture",
            "--override=colors-dark.background=ff0000",
            "sleep",
            "600",
        ]),
        &args.output,
        "foot.log",
        env,
        processes,
    )?;
    wait(|| window(&swaymsg, env), &args.output)?;
    ipc(&swaymsg, "seat seat0 cursor set 10 10", env)?;
    thread::sleep(Duration::from_millis(300));
    Ok(swaymsg)
}
