use super::*;
#[path = "../../fixture-support/private_bus.rs"]
mod private_bus;

pub(super) fn environment(launcher: &Path, private: &PrivateRoot) -> Result<Environment> {
    let mut values = launcher_environment(launcher)?;
    for key in [
        "HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
    ] {
        let path = private.0.join(key.to_lowercase());
        fs::create_dir(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        values.insert(key.to_owned(), path.display().to_string());
    }
    isolated::headless(&mut values);
    Ok(values)
}
pub(super) fn bus(private: &PrivateRoot, values: &mut Environment, output: &Path) -> Result<Child> {
    let bus_config = private.0.join("bus.conf");
    fs::write(
        &bus_config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            values["XDG_RUNTIME_DIR"]
        ),
    )?;
    let bus_log = File::create(output.join("bus.log"))?;
    let mut bus = private_bus::daemon(program("dbus-daemon", &*values)?, &bus_config, &*values)
        .stdin(Stdio::null())
        .stderr(Stdio::from(bus_log))
        .process_group(0)
        .spawn()?;
    let stdout = bus.stdout.take().ok_or("Bus address pipe missing")?;
    let address = bus_address(stdout)?;
    require(
        address.starts_with("unix:"),
        format!(
            "Private bus did not start: {}",
            fs::read_to_string(output.join("bus.log")).unwrap_or_default()
        ),
    )?;
    values.insert("DBUS_SESSION_BUS_ADDRESS".into(), address.trim().into());
    Ok(bus)
}
fn bus_address(stdout: std::process::ChildStdout) -> Result<String> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut address = String::new();
        let result = BufReader::new(stdout)
            .read_line(&mut address)
            .map(|_| address);
        let _ = sender.send(result);
    });
    Ok(receiver.recv_timeout(Duration::from_secs(5))??)
}
