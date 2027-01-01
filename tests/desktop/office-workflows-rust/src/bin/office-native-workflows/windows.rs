use super::*;
impl Native {
    pub(super) fn out(&self, name: &str) -> PathBuf {
        self.options.output.join(name)
    }
    pub(super) fn command(&self, program: &str, args: &[&str]) -> Result<String> {
        let output = Command::new(program)
            .args(args)
            .env_clear()
            .envs(&self.env)
            .output()?;
        ensure(
            output.status.success(),
            format!(
                "{program} {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
    pub(super) fn launch(
        &mut self,
        program: &str,
        args: &[&str],
        label: &str,
        pipe: bool,
    ) -> Result<usize> {
        let log = File::create(self.out(&format!("{label}.log")))?;
        let mut c = Command::new(program);
        c.args(args)
            .env_clear()
            .envs(&self.env)
            .stdout(log.try_clone()?)
            .stderr(log);
        if pipe {
            c.stdin(Stdio::piped());
        }
        // SAFETY: The post-fork hook captures nothing and only calls setsid
        // and reads errno on failure, without allocating or locking.
        unsafe {
            c.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        self.processes.push(Managed(c.spawn()?));
        Ok(self.processes.len() - 1)
    }
    pub(super) fn start_atspi(&mut self) -> Result<()> {
        let (prefix, session) = self.launch_accessibility()?;
        let bus = zbus::blocking::connection::Builder::address(session.as_str())?.build()?;
        let dbus = Proxy::new(
            &bus,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )?;
        wait("private AT-SPI bus owner", || {
            let owned: bool = dbus.call("NameHasOwner", &("org.a11y.Bus",))?;
            Ok(owned.then_some(()))
        })?;
        let status = Proxy::new(&bus, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status")?;
        status.set_property("IsEnabled", true)?;
        let service = Proxy::new(&bus, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")?;
        let address: String = service.call("GetAddress", &())?;
        ensure(
            address.starts_with("unix:path=/run/fixture/"),
            "AT-SPI bus escaped private runtime",
        )?;
        self.env
            .insert("AT_SPI_BUS_ADDRESS".into(), address.clone());
        self.env.insert("QT_ACCESSIBILITY".into(), "1".into());
        self.env.insert("GTK_A11Y".into(), "atspi".into());
        self.env.insert("NO_AT_BRIDGE".into(), "0".into());
        self.env.insert(
            "GTK_MODULES".into(),
            prefix
                .join("lib/gtk-2.0/modules/libatk-bridge.so")
                .display()
                .to_string(),
        );
        let registry = prefix.join("libexec/at-spi2-registryd");
        self.launch(
            registry.to_str().ok_or("AT-SPI registry path")?,
            &[],
            "a11y-registry",
            false,
        )?;
        let a11y = atspi::Atspi::connect(&address)?;
        self.a11y = Some(a11y);
        self.set_fact(
            "privateAccessibility",
            json!({"address":address,"prefix":prefix}),
        );
        Ok(())
    }
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.command("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn live_pid(&self) -> Result<Option<i64>> {
        let path =
            Path::new("/run/fixture").join(format!("lumen-profile-{}.json", self.options.name()));
        if !path.exists() {
            return Ok(None);
        }
        let value: Value = serde_json::from_slice(&fs::read(path)?)?;
        let rows = value["pids"].as_array().ok_or("Profile PID list missing")?;
        Ok(if rows.len() == 1 {
            rows[0].as_i64()
        } else {
            None
        })
    }
    pub(super) fn native(&self) -> Result<Option<Value>> {
        let Some(pid) = self.live_pid()? else {
            return Ok(None);
        };
        let tree = self.tree()?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        let result = all
            .into_iter()
            .filter(|node| {
                node["pid"] == pid
                    && node["app_id"] == format!("ai.storyteller.{}", self.options.name())
                    && ["con", "floating_con"].contains(&node["type"].as_str().unwrap_or(""))
                    && node["rect"]["width"].as_i64().is_some_and(|w| w > 0)
            })
            .cloned()
            .collect::<Vec<_>>();
        Ok(if result.len() == 1 {
            Some(result[0].clone())
        } else {
            None
        })
    }
    pub(super) fn listener(&self) -> bool {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_ok()
    }
}
impl Native {
    fn launch_accessibility(&mut self) -> Result<(PathBuf, String)> {
        let prefix = self
            .options
            .at_spi_prefix
            .as_ref()
            .ok_or("AT-SPI prefix required")?
            .canonicalize()?;
        ensure(
            prefix.starts_with("/nix/store"),
            "Immutable AT-SPI runtime required",
        )?;
        let session = self
            .env
            .get("DBUS_SESSION_BUS_ADDRESS")
            .ok_or("Private chooser bus required")?
            .clone();
        let launcher = prefix.join("libexec/at-spi-bus-launcher");
        ensure(launcher.is_file(), "AT-SPI launcher missing")?;
        self.launch(
            launcher.to_str().ok_or("AT-SPI launcher path")?,
            &["--launch-immediately"],
            "a11y-bus",
            false,
        )?;
        Ok((prefix, session))
    }
}

impl Managed {
    pub(super) fn signal(&mut self, signal: libc::c_int) -> bool {
        let Ok(group) = libc::pid_t::try_from(self.0.id()) else {
            return false;
        };
        if group <= 1 || !matches!(self.0.try_wait(), Ok(None)) {
            return false;
        }
        // SAFETY: Native::launch requires setsid to succeed. The unreaped
        // leader owns this positive group ID until the child is collected.
        unsafe { libc::killpg(group, signal) == 0 }
    }
}
