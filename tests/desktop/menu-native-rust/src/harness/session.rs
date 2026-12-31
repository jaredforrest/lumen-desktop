use super::*;
fn private_path() -> Result<PathBuf> {
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let path = PathBuf::from(format!("/tmp/lumen-menu-{}-{nonce}", std::process::id()));
    fs::create_dir(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    Ok(path)
}
fn socket_inode() -> Option<u64> {
    let path = format!("/run/user/{}/at-spi/bus_0", unsafe { libc::getuid() });
    fs::metadata(path).ok().map(|data| data.ino())
}
pub fn private_session(options: &Options) -> Result<()> {
    let before = socket_inode();
    let private = private_path()?;
    let result = (|| -> Result<()> {
        fs::write(
            private.join("bus.conf"),
            format!(
                "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                    own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
                private.display()
            ),
        )?;
        let vars = environment(&private);
        let status = Command::new("dbus-run-session")
            .arg(format!(
                "--config-file={}",
                private.join("bus.conf").display()
            ))
            .arg("--")
            .arg(env::current_exe()?)
            .args(env::args_os().skip(1))
            .arg("--inside")
            .env_clear()
            .envs(&vars)
            .status()?;
        require(
            status.success(),
            format!("Private menu fixture exited {status}"),
        )?;
        require(
            before == socket_inode(),
            "Live accessibility socket changed",
        )?;
        let result = options.output.join("result.json");
        let mut value = read(&result)?;
        value["liveSocketUnchanged"] = json!(true);
        save(&result, &value)
    })();
    let cleanup = fs::remove_dir_all(&private);
    cleanup?;
    result
}
fn environment(private: &Path) -> BTreeMap<String, String> {
    let mut vars: BTreeMap<String, String> = env::vars().collect();
    vars.insert("HOME".into(), private.display().to_string());
    vars.insert("XDG_RUNTIME_DIR".into(), private.display().to_string());
    for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
        vars.insert(
            format!("XDG_{key}_HOME"),
            private.join(key.to_lowercase()).display().to_string(),
        );
    }
    for key in [
        "AT_SPI_BUS_ADDRESS",
        "NO_AT_BRIDGE",
        "GTK_A11Y",
        "DBUS_SESSION_BUS_ADDRESS",
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
    ] {
        vars.remove(key);
    }
    vars.insert("GSETTINGS_BACKEND".into(), "memory".into());
    vars.insert("QT_ACCESSIBILITY".into(), "1".into());
    vars.insert("QT_LINUX_ACCESSIBILITY_ALWAYS_ON".into(), "1".into());
    vars.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", private.display()),
    );
    vars
}
