use super::*;

fn launcher_environment(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let output = Command::new(launcher).arg("--print-env0").output()?;
    require(output.status.success(), "Launcher environment unavailable")?;
    let mut vars = BTreeMap::new();
    for part in output.stdout.split(|byte| *byte == 0) {
        if let Some((key, value)) = std::str::from_utf8(part)?.split_once('=') {
            vars.insert(key.to_owned(), value.to_owned());
        }
    }
    Ok(vars)
}
pub(super) fn headless_environment(options: &Options) -> Result<BTreeMap<String, String>> {
    let mut vars = launcher_environment(&options.launcher)?;
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        (
            "WLR_RENDERER",
            if options.effects { "gles2" } else { "pixman" },
        ),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if options.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("GDK_BACKEND", "wayland"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
    ] {
        vars.insert(key.into(), value.into());
    }
    for key in [
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(key);
    }
    Ok(vars)
}
impl Fixture {
    pub(super) fn setup_compositor(&mut self) -> Result<()> {
        let config = self.options.output.join("sway.conf");
        let size = if self.options.scenario != "session" {
            "1440x1000"
        } else {
            "1280x800"
        };
        fs::write(
            &config,
            format!(
                "output HEADLESS-1 resolution {size}\nxwayland disable\nseat seat0 fallback true\nfocus_follows_mouse \
                    no\nfor_window [title=\"^Session Options$\"] floating enable, border none\n"
            ),
        )?;
        let sway = self.options.sway.clone();
        let mut arguments = vec!["--unsupported-gpu", "-c", config.to_str().unwrap()];
        if self.options.scenario == "identity"
            || self.options.scenario.starts_with("window-mru")
            || self.options.scenario.starts_with("projection")
        {
            arguments.push("-d");
        }
        self.launch(&sway, &arguments, "sway.log")?;
        let socket = wait("private compositor", || {
            first_file(&self.runtime, "sway-ipc", ".lock")
        })?;
        let display = wait("private Wayland display", || {
            first_file(&self.runtime, "wayland-", ".lock")
        })?;
        self.vars
            .insert("SWAYSOCK".into(), socket.display().to_string());
        self.vars.insert(
            "WAYLAND_DISPLAY".into(),
            display.file_name().unwrap().to_string_lossy().into_owned(),
        );
        Ok(())
    }
    pub(super) fn prepare_session(&mut self) -> Result<()> {
        let helper = self.runtime.join("bin");
        fs::create_dir(&helper)?;
        symlink(self.sibling("systemctl")?, helper.join("systemctl"))?;
        self.prepend_path(&helper)?;
        self.vars.insert(
            "LUMEN_TEST_ACTION_MARKER".into(),
            self.options
                .output
                .join("host-actions")
                .display()
                .to_string(),
        );
        let palette = read(&self.assets.join("appearance/palette.json"))?;
        let appearance = PathBuf::from(
            self.vars
                .get("XDG_STATE_HOME")
                .ok_or("State directory missing")?,
        )
        .join("lumen-desktop/appearance.json");
        fs::create_dir_all(appearance.parent().unwrap())?;
        save(
            &appearance,
            &json!({"font":palette["font"],"palette":palette["light"],"preferences":{}}),
        )?;
        let uri = format!("file://{}", self.assets.join("shell").display());
        fs::write(
            &self.qml,
            include_str!("../../session.qml.template").replace("__SHELL_URI__", &uri),
        )?;
        Ok(())
    }
    pub(super) fn prepend_path(&mut self, directory: &Path) -> Result<()> {
        let prior = self.vars.get("PATH").ok_or("PATH missing")?;
        self.vars
            .insert("PATH".into(), format!("{}:{prior}", directory.display()));
        Ok(())
    }
}
