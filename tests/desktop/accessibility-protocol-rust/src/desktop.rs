use super::*;
impl Fixture {
    pub(super) fn a11y(&self) -> Result<&Connection> {
        self.a11y.as_ref().ok_or_else(|| fail("AT-SPI not started"))
    }
    pub(super) fn start_a11y(&mut self) -> Result<()> {
        let exe = self.o.atspi.join("libexec/at-spi-bus-launcher");
        self.start(
            &[
                exe.to_str().ok_or("AT-SPI path")?,
                "--launch-immediately",
                "--a11y=1",
                "--screen-reader=1",
            ],
            "bus.log",
        )?;
        let bus = Connection::session()?;
        check("private bus launcher ownership", || {
            has_owner(&bus, "org.a11y.Bus")
        })?;
        let proxy = Proxy::new(&bus, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")?;
        let address: String = proxy.call("GetAddress", &())?;
        ensure(
            address.starts_with(&format!("unix:path={}/", self.runtime.display())),
            "AT-SPI bus outside private runtime",
        )?;
        self.bus_address = address.clone();
        self.env
            .insert("AT_SPI_BUS_ADDRESS".into(), address.clone());
        self.check_status(&bus)?;
        let reg = self.o.atspi.join("libexec/at-spi2-registryd");
        self.start(&[reg.to_str().ok_or("registry path")?], "registry.log")?;
        let a11y = zbus::blocking::connection::Builder::address(address.as_str())?.build()?;
        check("private accessibility registry", || {
            has_owner(&a11y, "org.a11y.atspi.Registry")
        })?;
        self.a11y = Some(a11y);
        Ok(())
    }
    pub(super) fn start_sway(&mut self) -> Result<()> {
        fs::write(
            self.output("sway.conf"),
            "output HEADLESS-1 resolution 1000x1000\nseat seat0 fallback true\n",
        )?;
        let sway = self.o.sway.clone();
        let config = self.output("sway.conf");
        self.start(
            &[
                sway.to_str().ok_or("sway path")?,
                "--unsupported-gpu",
                "-c",
                config.to_str().ok_or("config path")?,
            ],
            "sway.log",
        )?;
        let runtime = self.runtime.clone();
        let socket = wait("private compositor", || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|v| v.ok())
                .map(|v| v.path())
                .find(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with("sway-ipc."))
                }))
        })?;
        self.env
            .insert("SWAYSOCK".into(), socket.display().to_string());
        let display = wait("private display", || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|v| v.ok())
                .map(|v| v.file_name().to_string_lossy().to_string())
                .find(|n| n.starts_with("wayland-") && !n.ends_with(".lock")))
        })?;
        self.env.insert("WAYLAND_DISPLAY".into(), display);
        self.start(&["wtype", "-s", "30000"], "keyboard.log")?;
        thread::sleep(Duration::from_millis(100));
        Ok(())
    }
    pub(super) fn shell(&mut self) -> Result<()> {
        let qs = self.o.quickshell.clone();
        let dir = self.dir.clone();
        self.start(
            &[
                qs.to_str().ok_or("quickshell path")?,
                "-p",
                dir.to_str().ok_or("fixture path")?,
            ],
            "fixture.log",
        )?;
        check("fixture window", || {
            Ok(self.ipc("status")?["visible"] == true)
        })
    }
    pub(super) fn ipc(&self, method: &str) -> Result<Value> {
        let s = self.cmd(&[
            self.o.quickshell.to_str().ok_or("quickshell path")?,
            "-p",
            self.dir.to_str().ok_or("fixture path")?,
            "ipc",
            "call",
            "a11yFixture",
            method,
        ])?;
        Ok(serde_json::from_str(&s).unwrap_or(Value::String(s)))
    }
    pub(super) fn desktop_ipc(&self, method: &str, values: &[&str]) -> Result<Value> {
        let mut args = vec![
            self.o.quickshell.to_str().ok_or("quickshell path")?,
            "-p",
            self.source.to_str().ok_or("source path")?,
            "ipc",
            "call",
            "desktop",
            method,
        ];
        args.extend(values);
        let s = self.cmd(&args)?;
        Ok(serde_json::from_str(&s).unwrap_or(Value::String(s)))
    }
    pub(super) fn keys(&self, keys: &[&str]) -> Result<()> {
        let mut args = vec!["wtype", "-s", "200"];
        args.extend(keys);
        self.cmd(&args)?;
        Ok(())
    }

    fn check_status(&self, bus: &Connection) -> Result<()> {
        let props = Proxy::new(
            &bus,
            "org.a11y.Bus",
            "/org/a11y/bus",
            "org.freedesktop.DBus.Properties",
        )?;
        let all: std::collections::HashMap<String, OwnedValue> =
            props.call("GetAll", &("org.a11y.Status",))?;
        ensure(
            bool::try_from(all.get("IsEnabled").ok_or("IsEnabled")?.try_clone()?)?
                && bool::try_from(
                    all.get("ScreenReaderEnabled")
                        .ok_or("ScreenReaderEnabled")?
                        .try_clone()?,
                )?,
            "private AT-SPI status",
        )?;
        save(
            &self.output("bus-status.json"),
            &json!({"IsEnabled":true,"ScreenReaderEnabled":true}),
        )?;
        Ok(())
    }
}
