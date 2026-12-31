use super::*;

pub(super) fn guard_daemon() -> Result<()> {
    let real = env::var_os("LUMEN_REAL_DBUS_DAEMON").ok_or("Missing real dbus-daemon")?;
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.iter().any(|arg| arg == "--session") {
        return Err("Ambient bus configuration".into());
    }
    let config = args
        .iter()
        .find_map(|arg| arg.to_str()?.strip_prefix("--config-file="))
        .ok_or("Missing explicit bus configuration")?;
    if config.starts_with("/etc/") {
        return Err("Ambient bus configuration".into());
    }
    let source = fs::read_to_string(config)?;
    if !source.contains("<listen>unix:tmpdir=")
        || source.contains("<include")
        || source.contains("<servicedir")
        || source.contains("<standard_session_servicedirs")
    {
        return Err("Bus configuration permits ambient activation".into());
    }
    Err(Command::new(real).args(args).exec().into())
}

pub(super) fn bus_command(
    output: &std::path::Path,
    root: &Path,
    daemon: &std::path::Path,
    current: &std::path::Path,
) -> Result<Command> {
    let guard_dir = output.join("bin");
    fs::create_dir(&guard_dir)?;
    symlink(current, guard_dir.join("dbus-daemon"))?;
    let config = output.join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            root.display()
        ),
    )?;
    let log = File::create(output.join("bus.log"))?;
    let mut command = Command::new(guard_dir.join("dbus-daemon"));
    command
        .args(["--nofork", "--print-address=1"])
        .arg(format!("--config-file={}", config.display()))
        .env("LUMEN_REAL_DBUS_DAEMON", daemon)
        .stdout(Stdio::piped())
        .stderr(log);
    Ok(command)
}

pub(super) fn start_bus(processes: &mut Processes, mut command: Command) -> Result<String> {
    let mut bus = command.spawn()?;
    let mut ready = libc::pollfd {
        fd: bus.stdout.as_ref().ok_or("Missing bus output")?.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // The private bus must announce its address promptly, including when the guard rejects it.
    let observed = unsafe { libc::poll(&mut ready, 1, 5000) };
    if observed <= 0 || ready.revents & libc::POLLIN == 0 {
        let _ = bus.kill();
        let _ = bus.wait();
        return Err("Private bus failed to start within five seconds".into());
    }
    let mut address = String::new();
    BufReader::new(bus.stdout.take().ok_or("Missing bus output")?).read_line(&mut address)?;
    expect(
        address.starts_with("unix:"),
        "Private bus did not publish an address",
    )?;
    let address = address.trim().to_owned();
    processes.0.push(bus);
    Ok(address)
}
