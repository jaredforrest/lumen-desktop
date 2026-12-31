use super::*;
pub(super) fn live_inode() -> Option<u64> {
    fs::metadata(format!("/run/user/{}/at-spi/bus_0", unsafe {
        libc::getuid()
    }))
    .ok()
    .map(|m| m.ino())
}
pub(super) fn private_session(o: &Options) -> Result<()> {
    let before = live_inode();
    let tmp = tempfile::Builder::new().prefix("lumen-atspi-").tempdir()?;
    let dir = tmp.path();
    fs::write(
        dir.join("bus.conf"),
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            dir.display()
        ),
    )?;
    let mut vars: BTreeMap<String, String> = env::vars().collect();
    vars.insert("HOME".into(), dir.display().to_string());
    vars.insert("XDG_RUNTIME_DIR".into(), dir.display().to_string());
    for k in ["CONFIG", "STATE", "CACHE", "DATA"] {
        vars.insert(
            format!("XDG_{k}_HOME"),
            dir.join(k.to_lowercase()).display().to_string(),
        );
    }
    for k in [
        "AT_SPI_BUS_ADDRESS",
        "NO_AT_BRIDGE",
        "GTK_A11Y",
        "DBUS_SESSION_BUS_ADDRESS",
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
    ] {
        vars.remove(k);
    }
    for (k, v) in [
        ("GSETTINGS_BACKEND", "memory"),
        ("QT_ACCESSIBILITY", "1"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
    ] {
        vars.insert(k.into(), v.into());
    }
    vars.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", dir.display()),
    );
    let status = Command::new("dbus-run-session")
        .arg(format!("--config-file={}", dir.join("bus.conf").display()))
        .arg("--")
        .arg(env::current_exe()?)
        .args(env::args_os().skip(1))
        .arg("--inside")
        .env_clear()
        .envs(&vars)
        .status()?;
    ensure(before == live_inode(), "Live accessibility socket changed")?;
    ensure(status.success(), format!("Inside fixture exited {status}"))?;
    let result = o.output.join("result.json");
    let mut v = load(&result)?;
    v["liveSocketUnchanged"] = json!(true);
    save(&result, &v)
}
pub(super) fn has_owner(bus: &Connection, name: &str) -> Result<bool> {
    let dbus = Proxy::new(
        bus,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )?;
    Ok(dbus.call("NameHasOwner", &(name,))?)
}
pub(super) fn overview_helper() -> Result<()> {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let v: Value = serde_json::from_str(&line)?;
    let output = PathBuf::from(env::var("LUMEN_FIXTURE_OUT")?);
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(output.join("group-requests.jsonl"))?;
    writeln!(log, "{v}")?;
    println!(
        "{}",
        json!({"windows":[{"id":101,"pid":202,"title":"Fixture document","app":"Editor",
                    "application":"org.example.Editor","workspace":"1","group":"Editor"}],"workspaces":[],"outputs":[],
                "assignments":{},"autoReorder":false,"revision":1,"sessionEpoch":"fixture-epoch",
                "windowGroups":{"enabled":true,"locked":false,"revision":7,
                    "groups":[{"id":1,"members":[{"id":101,"pid":202}],"selected":true,"suspended":false},
                    {"id":2,"members":[{"id":102,"pid":203}],"selected":false,"suspended":false}]}})
    );
    Ok(())
}
pub(super) fn calendar_helper() -> Result<()> {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let _: Value = serde_json::from_str(&line)?;
    println!(
        "{}",
        json!({"configured":false,"events":[],"monthEvents":[],"days":[],"total":0,"providers":[]})
    );
    Ok(())
}
