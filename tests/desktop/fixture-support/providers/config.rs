use super::*;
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
