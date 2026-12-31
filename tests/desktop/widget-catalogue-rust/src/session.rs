use super::*;
#[derive(Default)]
struct Args {
    output: Option<PathBuf>,
    source: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    theme: String,
    effects: bool,
    inside: bool,
}
impl Options {
    pub(super) fn parse() -> Result<Self> {
        let mut raw = Args {
            theme: "dark".to_owned(),
            ..Args::default()
        };
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            raw.accept(arg, &mut args)?;
        }
        let Args {
            output,
            source,
            launcher,
            sway,
            pointer,
            theme,
            effects,
            inside,
        } = raw;
        require(theme == "light" || theme == "dark", "Unknown widget theme")?;
        Ok(Self {
            output: env::current_dir()?.join(output.ok_or("--output required")?),
            source: source.unwrap_or(env::current_dir()?).canonicalize()?,
            launcher: launcher.ok_or("--launcher required")?.canonicalize()?,
            sway: sway.ok_or("--sway required")?.canonicalize()?,
            pointer: pointer.ok_or("--pointer-tool required")?.canonicalize()?,
            theme,
            effects,
            inside,
        })
    }
}
impl Args {
    fn accept(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--source") => {
                self.source = Some(PathBuf::from(args.next().ok_or("Missing source")?))
            }
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--pointer-tool") => {
                self.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
            }
            _ => self.display(arg, args)?,
        }
        Ok(())
    }
    fn display(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--theme") => {
                self.theme = args
                    .next()
                    .ok_or("Missing theme")?
                    .to_string_lossy()
                    .into_owned()
            }
            Some("--effects") => self.effects = true,
            Some("--inside") => self.inside = true,
            _ => return Err(fail("Unknown widget catalogue option")),
        }
        Ok(())
    }
}
pub(super) fn private_session() -> Result<()> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let root = PathBuf::from(format!("/tmp/lwc-{}-{nanos}", std::process::id()));
    fs::create_dir(&root)?;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
    let bus_config = root.join("bus.conf");
    fs::write(
        &bus_config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth><policy \
                context=\"default\"><allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow \
                own=\"*\"/></policy></busconfig>",
            root.display()
        ),
    )?;
    let mut cmd = Command::new("dbus-run-session");
    cmd.arg(format!("--config-file={}", bus_config.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .args(env::args_os().skip(1))
        .arg("--inside")
        .env("HOME", &root)
        .env("XDG_RUNTIME_DIR", &root)
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/absent-system", root.display()),
        );
    for (key, dir) in [
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_CACHE_HOME", "cache"),
        ("XDG_DATA_HOME", "data"),
    ] {
        let path = root.join(dir);
        fs::create_dir(&path)?;
        cmd.env(key, path);
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        cmd.env_remove(key);
    }
    let status = cmd.status();
    let _ = fs::remove_dir_all(&root);
    require(status?.success(), "Private widget fixture failed")
}
