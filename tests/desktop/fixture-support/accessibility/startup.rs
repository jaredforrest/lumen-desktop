use super::*;

impl Harness {
    pub(super) fn start_a11y(&mut self) -> Result<()> {
        let session = self
            .env
            .get("DBUS_SESSION_BUS_ADDRESS")
            .ok_or("session bus")?
            .clone();
        let bus = self.connection(&session)?;
        let atspi = self.opt.atspi.clone();
        self.launch(
            &[
                atspi
                    .join("libexec/at-spi-bus-launcher")
                    .display()
                    .to_string(),
                "--launch-immediately".into(),
            ],
            "a11y-bus.log",
        )?;
        wait("private accessibility bus", || {
            Ok(self.name_owner(&bus, "org.a11y.Bus")?.then_some(()))
        })?;
        let address: String = self.rt.block_on(async {
            let status =
                Proxy::new(&bus, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status").await?;
            status.set_property("IsEnabled", true).await?;
            let proxy = Proxy::new(&bus, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus").await?;
            proxy.call("GetAddress", &()).await
        })?;
        ensure(
            address.starts_with(&format!("unix:path={}/", self.runtime.display())),
            "AT-SPI bus escaped private runtime",
        )?;
        self.env
            .insert("AT_SPI_BUS_ADDRESS".into(), address.clone());
        self.launch(
            &[atspi
                .join("libexec/at-spi2-registryd")
                .display()
                .to_string()],
            "registry.log",
        )?;
        let a11y = self.connection(&address)?;
        wait("private accessibility registry", || {
            Ok(self
                .name_owner(&a11y, "org.a11y.atspi.Registry")?
                .then_some(()))
        })?;
        self.a11y = Some(a11y);
        Ok(())
    }
    pub(super) fn start_sway(&mut self, offscreen: bool) -> Result<()> {
        fs::write(
            self.opt.output.join("sway.conf"),
            "output HEADLESS-1 resolution 800x600\nseat seat0 fallback true\n",
        )?;
        for (key, val) in [
            (
                "QT_QPA_PLATFORM",
                if offscreen { "offscreen" } else { "wayland" },
            ),
            ("QT_QPA_PLATFORMTHEME", "generic"),
            ("QT_QUICK_BACKEND", "software"),
            ("QT_ACCESSIBILITY", "1"),
            ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
            ("WLR_BACKENDS", "headless"),
            ("WLR_RENDERER", "pixman"),
            ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ] {
            self.env.insert(key.into(), val.into());
        }
        for key in [
            "NO_AT_BRIDGE",
            "GTK_A11Y",
            "SWAYSOCK",
            "WAYLAND_DISPLAY",
            "DISPLAY",
        ] {
            self.env.remove(key);
        }
        let config = self.opt.output.join("sway.conf");
        self.launch_sway(&config)?;
        self.env.insert("QT_QPA_PLATFORM".into(), "wayland".into());
        Ok(())
    }

    pub(super) fn launch_sway(&mut self, config: &Path) -> Result<()> {
        self.launch(
            &[
                self.opt.sway.display().to_string(),
                "--unsupported-gpu".into(),
                "-c".into(),
                config.display().to_string(),
            ],
            "sway.log",
        )?;
        let runtime = self.runtime.clone();
        let socket = wait("private compositor", || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .find(|path| {
                    path.file_name()
                        .is_some_and(|v| v.to_string_lossy().starts_with("sway-ipc."))
                }))
        })?;
        self.env
            .insert("SWAYSOCK".into(), socket.display().to_string());
        let display = wait("private display", || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .find(|name| name.starts_with("wayland-") && !name.ends_with(".lock")))
        })?;
        self.env.insert("WAYLAND_DISPLAY".into(), display);
        Ok(())
    }
}
