use super::*;

#[path = "../../fixture-support/providers/session.rs"]
mod bus;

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
    bus::start_bus(processes, command)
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
    // Keep ownership across every startup failure, including malformed output.
    processes.0.push(provider.spawn()?);
    let provider = processes
        .0
        .last_mut()
        .ok_or("Missing reader provider child")?;
    let mut ready = libc::pollfd {
        fd: provider
            .stdout
            .as_ref()
            .ok_or("Missing provider output")?
            .as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: ready is one writable pollfd. The provider still owns the
    // stdout pipe, which we take only after readiness is confirmed.
    let observed = unsafe { libc::poll(&mut ready, 1, 5000) };
    if observed <= 0 || ready.revents & libc::POLLIN == 0 {
        return Err("Reader provider did not start".into());
    }
    let mut line = String::new();
    BufReader::new(provider.stdout.take().ok_or("Missing provider output")?)
        .read_line(&mut line)?;
    expect(
        line.trim() == "ready",
        "Reader provider did not become ready",
    )?;
    Ok(())
}
