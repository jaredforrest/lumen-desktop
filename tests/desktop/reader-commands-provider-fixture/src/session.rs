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
pub(super) fn private_bus(
    output: &Path,
    root: &Path,
    current: &Path,
    processes: &mut Processes,
) -> Result<String> {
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
    let daemon = env::var_os("LUMEN_DBUS_DAEMON").unwrap_or_else(|| "dbus-daemon".into());
    let mut command = Command::new(guard_dir.join("dbus-daemon"));
    command
        .args(["--nofork", "--print-address=1"])
        .arg(format!("--config-file={}", config.display()))
        .env("LUMEN_REAL_DBUS_DAEMON", daemon)
        .stdout(Stdio::piped())
        .stderr(File::create(output.join("bus.log"))?);
    let mut child = command.spawn()?;
    let mut ready = libc::pollfd {
        fd: child
            .stdout
            .as_ref()
            .ok_or("Missing bus output")?
            .as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let observed = unsafe { libc::poll(&mut ready, 1, 5000) };
    if observed <= 0 || ready.revents & libc::POLLIN == 0 {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Private bus failed to start".into());
    }
    let mut address = String::new();
    BufReader::new(child.stdout.take().ok_or("Missing bus output")?).read_line(&mut address)?;
    if !address.starts_with("unix:") {
        return Err("Private bus did not publish a Unix address".into());
    }
    processes.0.push(child);
    Ok(address.trim().into())
}

pub(super) fn launch(
    output: &std::path::Path,
    root: &Path,
    current: &std::path::Path,
    processes: &mut Processes,
    address: &str,
) -> Result<()> {
    let mut provider = Command::new(current);
    provider.arg("--serve").arg(root);
    command_env(&mut provider, root, address);
    provider
        .stdout(Stdio::piped())
        .stderr(File::create(output.join("provider.log"))?);
    let mut provider = provider.spawn()?;
    let mut ready = libc::pollfd {
        fd: provider
            .stdout
            .as_ref()
            .ok_or("Missing provider output")?
            .as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let observed = unsafe { libc::poll(&mut ready, 1, 5000) };
    if observed <= 0 || ready.revents & libc::POLLIN == 0 {
        let _ = provider.kill();
        let _ = provider.wait();
        return Err("Reader provider did not start".into());
    }
    let mut line = String::new();
    BufReader::new(provider.stdout.take().ok_or("Missing provider output")?)
        .read_line(&mut line)?;
    expect(
        line.trim() == "ready",
        "Reader provider did not become ready",
    )?;
    processes.0.push(provider);
    Ok(())
}
