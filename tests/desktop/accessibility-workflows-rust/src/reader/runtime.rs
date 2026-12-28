use super::*;

impl Harness {
    pub(super) fn reader_tools(&mut self) -> Result<ReaderTools> {
        let tool = self.opt.extra("--speech-tool")?.canonicalize()?;
        let orca = self.opt.extra("--orca")?.canonicalize()?;
        let dispatcher = self.opt.extra("--dispatcher")?.canonicalize()?;
        let dispatcher_source = self.opt.extra("--dispatcher-source")?.canonicalize()?;
        let schema_compiler = self.opt.extra("--schema-compiler")?.canonicalize()?;
        let reader_command = self.opt.extras.get("--reader-command").map(PathBuf::from);
        let lock_client = self.opt.extras.get("--lock-client").map(PathBuf::from);
        ensure(
            tool.starts_with("/nix/store") && tool.is_file(),
            "Immutable speech tool required",
        )?;
        let proof: Value = serde_json::from_str(&self.call(&[
            tool.display().to_string(),
            "source-proof".into(),
            dispatcher_source.display().to_string(),
        ])?)?;
        save(&self.opt.output.join("source-proof.json"), &proof)?;
        Ok(ReaderTools {
            tool,
            orca,
            dispatcher,
            schema_compiler,
            reader_command,
            lock_client,
        })
    }
}

impl Harness {
    pub(super) fn reader_assets(&mut self) -> Result<PathBuf> {
        self.launcher_env()?;
        let assets = PathBuf::from(
            self.env
                .get("LUMEN_DESKTOP_ASSETS")
                .ok_or("desktop assets")?,
        );
        ensure(
            assets.starts_with("/nix/store") && assets.join("shell/AppLauncher.qml").is_file(),
            "Immutable installed QML assets required",
        )?;
        let source = assets.join("shell");
        let palette: Value =
            serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
        let appearance = Path::new(self.env.get("XDG_STATE_HOME").ok_or("state home")?)
            .join("lumen-desktop/appearance.json");
        fs::create_dir_all(appearance.parent().ok_or("appearance parent")?)?;
        save(
            &appearance,
            &json!({"font":palette["font"],"palette":palette["light"],"preferences":{}}),
        )?;
        Ok(source)
    }
}

impl Harness {
    pub(super) fn reader_env(&mut self) -> Result<()> {
        for (key, value) in [
            ("QT_QPA_PLATFORM", "wayland"),
            ("QT_QPA_PLATFORMTHEME", "generic"),
            ("QT_ACCESSIBILITY", "1"),
            ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
            ("GLOBAL_MENU_ENABLED", "0"),
            ("LUMEN_FILE_SERVICE", "0"),
            ("LUMEN_LAUNCH_SCOPES", "0"),
            ("WLR_BACKENDS", "headless"),
            ("WLR_LIBINPUT_NO_DEVICES", "1"),
            (
                "WLR_RENDERER",
                if self.opt.effects { "gles2" } else { "pixman" },
            ),
            ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
            ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
            ("QT_QUICK_BACKEND", "software"),
            ("GST_REGISTRY_FORK", "no"),
            ("GSETTINGS_BACKEND", "memory"),
            ("GDK_BACKEND", "wayland"),
            ("XDG_SESSION_TYPE", "wayland"),
        ] {
            self.env.insert(key.into(), value.into());
        }
        for key in [
            "NO_AT_BRIDGE",
            "GTK_A11Y",
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "SWAYSOCK",
        ] {
            self.env.remove(key);
        }
        self.env.insert(
            "BRLAPI_HOST".into(),
            self.runtime.join("absent-braille").display().to_string(),
        );
        self.env.insert(
            "PULSE_SERVER".into(),
            format!("unix:{}", self.runtime.join("absent-audio").display()),
        );
        self.env.insert(
            "ALSA_CONFIG_PATH".into(),
            self.runtime.join("absent-alsa").display().to_string(),
        );
        self.start_a11y()?;
        Ok(())
    }
}
