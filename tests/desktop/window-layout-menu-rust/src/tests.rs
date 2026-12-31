use super::*;

fn config(output: &Path, runtime: &Path) -> Result<PathBuf> {
    let path = output.join("test-bus.conf");
    fs::write(
        &path,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            runtime.display()
        ),
    )?;
    Ok(path)
}
#[test]
fn actual_bus_starts_at_short_private_socket() -> Result<()> {
    let root = PrivateRoot::new()?;
    let runtime = root.0.join("xdg_runtime_dir");
    fs::create_dir(&runtime)?;
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))?;
    let (mut bus, address) = start_bus(
        Path::new(env!("LUMEN_TEST_DBUS_DAEMON")),
        &config(&root.0, &runtime)?,
        &root.0,
        &BTreeMap::new(),
    )?;
    require(address.starts_with("unix:"), "Actual daemon address absent")?;
    require(
        bus.0.try_wait()?.is_none(),
        "Actual daemon exited after readiness",
    )?;
    bus.0.kill()?;
    bus.wait(5)?;
    Ok(())
}
#[test]
fn actual_bus_failure_retains_exit_and_stderr() -> Result<()> {
    let root = PrivateRoot::new()?;
    let invalid = root.0.join("invalid.conf");
    fs::write(&invalid, "<busconfig><broken></busconfig>")?;
    let error = match start_bus(
        Path::new(env!("LUMEN_TEST_DBUS_DAEMON")),
        &invalid,
        &root.0,
        &BTreeMap::new(),
    ) {
        Ok(_) => {
            return Err(fail(
                "Invalid real daemon configuration unexpectedly started",
            ));
        }
        Err(error) => error.to_string(),
    };
    let log = fs::read_to_string(root.0.join("bus.log"))?;
    require(
        !log.is_empty() && error.contains(&log),
        "Daemon stderr discarded",
    )?;
    require(
        error.contains("exit status: 1") && error.contains("Ok(Ok(\"\"))"),
        "EOF or actual exit status discarded",
    )?;
    require(
        fs::read_to_string(root.0.join("bus-startup-failure.txt"))? == error,
        "Retained diagnostic differs",
    )
}
#[test]
fn actual_overlong_socket_directory_fails_with_retained_cause() -> Result<()> {
    let root = PrivateRoot::new()?;
    let runtime = root.0.join("x".repeat(100));
    fs::create_dir(&runtime)?;
    let error = match start_bus(
        Path::new(env!("LUMEN_TEST_DBUS_DAEMON")),
        &config(&root.0, &runtime)?,
        &root.0,
        &BTreeMap::new(),
    ) {
        Ok(_) => return Err(fail("Overlong real UNIX socket unexpectedly started")),
        Err(error) => error.to_string(),
    };
    require(
        error.contains("too long"),
        format!("Expected actual socket bound failure: {error}"),
    )
}
