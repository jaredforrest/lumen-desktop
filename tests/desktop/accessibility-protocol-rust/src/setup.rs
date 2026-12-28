use super::*;
impl Fixture {
    pub(super) fn new(o: Options) -> Result<Self> {
        fs::create_dir(&o.output)?;
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let dir = o.output.join("fixture");
        fs::create_dir(&dir)?;
        Ok(Self {
            o,
            env: env::vars().collect(),
            runtime,
            source: PathBuf::new(),
            dir,
            children: Vec::new(),
            a11y: None,
            bus_address: String::new(),
            expected_stale: HashSet::new(),
            events: Vec::new(),
        })
    }
    pub(super) fn output(&self, n: &str) -> PathBuf {
        self.o.output.join(n)
    }
    pub(super) fn cmd(&self, args: &[&str]) -> Result<String> {
        let out = Command::new(args[0])
            .args(&args[1..])
            .env_clear()
            .envs(&self.env)
            .output()?;
        ensure(
            out.status.success(),
            format!(
                "{} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr)
            ),
        )?;
        Ok(String::from_utf8(out.stdout)?.trim().into())
    }
    pub(super) fn start(&mut self, args: &[&str], log: &str) -> Result<()> {
        let file = File::create(self.output(log))?;
        let mut cmd = Command::new(args[0]);
        cmd.args(&args[1..])
            .env_clear()
            .envs(&self.env)
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file));
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        self.children.push(ChildProcess(cmd.spawn()?));
        Ok(())
    }
    pub(super) fn launcher_env(&mut self) -> Result<()> {
        let out = Command::new(&self.o.launcher)
            .arg("--print-env0")
            .output()?;
        ensure(out.status.success(), "launcher env")?;
        for part in out.stdout.split(|b| *b == 0) {
            if let Some(i) = part.iter().position(|b| *b == b'=') {
                self.env.insert(
                    String::from_utf8(part[..i].to_vec())?,
                    String::from_utf8(part[i + 1..].to_vec())?,
                );
            }
        }
        Ok(())
    }
    pub(super) fn setup(&mut self) -> Result<()> {
        self.launcher_env()?;
        self.configure()?;
        let assets = PathBuf::from(
            self.env
                .get("LUMEN_DESKTOP_ASSETS")
                .ok_or("LUMEN_DESKTOP_ASSETS missing")?,
        );
        copy_tree(&assets, &self.dir.join("assets"))?;
        self.source = self.dir.join("assets/shell");
        let palette = load(&self.dir.join("assets/appearance/palette.json"))?;
        let appearance = Path::new(self.env.get("XDG_STATE_HOME").ok_or("XDG_STATE_HOME")?)
            .join("lumen-desktop/appearance.json");
        fs::create_dir_all(appearance.parent().ok_or("appearance parent")?)?;
        save(
            &appearance,
            &json!({"font":palette["font"],"palette":palette["light"],"preferences":{}}),
        )?;
        fs::write(self.dir.join("shell.qml"), include_str!("../shell.qml"))?;
        let bin = self.dir.join("bin");
        fs::create_dir(&bin)?;
        symlink(env::current_exe()?, bin.join("lumen-window-overview"))?;
        self.env.insert(
            "PATH".into(),
            format!(
                "{}:{}",
                bin.display(),
                self.env.get("PATH").unwrap_or(&String::new())
            ),
        );
        self.env.insert(
            "LUMEN_FIXTURE_OUT".into(),
            self.o.output.display().to_string(),
        );
        Ok(())
    }

    fn configure(&mut self) -> Result<()> {
        for (k, v) in [
            ("QT_QPA_PLATFORM", "wayland"),
            ("QT_QPA_PLATFORMTHEME", "generic"),
            ("QT_QUICK_BACKEND", "software"),
            ("QT_ACCESSIBILITY", "1"),
            ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
            ("GSETTINGS_BACKEND", "memory"),
            ("WLR_BACKENDS", "headless"),
            ("WLR_RENDERER", "pixman"),
            ("WLR_LIBINPUT_NO_DEVICES", "1"),
            ("GLOBAL_MENU_ENABLED", "0"),
            ("LUMEN_FILE_SERVICE", "0"),
            ("LUMEN_LAUNCH_SCOPES", "0"),
        ] {
            self.env.insert(k.into(), v.into());
        }
        for k in [
            "NO_AT_BRIDGE",
            "GTK_A11Y",
            "AT_SPI_BUS_ADDRESS",
            "WAYLAND_DISPLAY",
            "SWAYSOCK",
            "DISPLAY",
        ] {
            self.env.remove(k);
        }
        Ok(())
    }
}
