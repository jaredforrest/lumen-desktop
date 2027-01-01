use super::*;

fn private_bus(output: &Path) -> Result<i32> {
    fs::create_dir(output)?;
    let private = tempfile::tempdir()?;
    let bus = private.path().join("bus.conf");
    fs::write(
        &bus,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            private.path().display()
        ),
    )?;
    let mut launch = Command::new("dbus-run-session");
    launch
        .arg(format!("--config-file={}", bus.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .args(["closures", "--output"])
        .arg(output)
        .arg("--inside");
    launch
        .env("HOME", private.path())
        .env("XDG_RUNTIME_DIR", private.path())
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/no-system-bus", private.path().display()),
        );
    let status = launch.status()?;
    Ok(status.code().unwrap_or(1))
}

pub(super) enum Mode {
    Serve,
    Inside,
    PrivateBus,
}
pub(super) fn closures(output: &Path, mode: Mode) -> Result<i32> {
    match mode {
        Mode::Serve => {
            closure_server(&output.join("owner"))?;
            return Ok(0);
        }
        Mode::PrivateBus => return private_bus(output),
        Mode::Inside => {}
    }
    let owner_file = output.join("owner");
    let log = File::create(output.join("server.log"))?;
    let child = Command::new(env::current_exe()?)
        .args(["closures", "--output"])
        .arg(output)
        .arg("--serve")
        .stdout(Stdio::null())
        .stderr(Stdio::from(log))
        .spawn()?;
    let mut server = ChildProcess(child);
    let owner = wait("Gio closure server", || {
        if server.0.try_wait()?.is_some() {
            return Err(fail("Gio closure server exited"));
        }
        Ok(fs::read_to_string(&owner_file)
            .ok()
            .filter(|value| value.starts_with(':')))
    })?;
    closure_calls(&owner)?;
    fs::write(
        output.join("result.json"),
        serde_json::to_vec_pretty(&json!({"passed":true,"immediate":20,"delayed":20}))?,
    )?;
    println!("PASS real Gio closure callbacks: 20 immediate and 20 delayed");
    Ok(0)
}
