use super::*;

fn private_path() -> Result<PathBuf> {
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let path = PathBuf::from(format!(
        "/tmp/lumen-lifecycle-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    Ok(path)
}
pub fn private_session() -> Result<()> {
    let private = private_path()?;
    let result = (|| -> Result<()> {
        let config = private.join("bus.conf");
        fs::write(
            &config,
            format!(
                "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth><policy \
                    context=\"default\"><allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow \
                    own=\"*\"/></policy></busconfig>",
                private.display()
            ),
        )?;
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
            "WAYLAND_DISPLAY",
            "DISPLAY",
            "SWAYSOCK",
            "DBUS_SESSION_BUS_ADDRESS",
            "AT_SPI_BUS_ADDRESS",
        ] {
            vars.remove(key);
        }
        vars.insert(
            "DBUS_SYSTEM_BUS_ADDRESS".into(),
            format!("unix:path={}/absent-system", private.display()),
        );
        let status = Command::new("dbus-run-session")
            .arg(format!("--config-file={}", config.display()))
            .arg("--")
            .arg(env::current_exe()?)
            .args(env::args_os().skip(1))
            .arg("--inside")
            .env_clear()
            .envs(&vars)
            .status()?;
        require(
            status.success(),
            format!("Private lifecycle fixture exited {status}"),
        )
    })();
    fs::remove_dir_all(&private)?;
    result
}
