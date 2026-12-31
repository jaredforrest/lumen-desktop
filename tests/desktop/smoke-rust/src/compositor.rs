use super::*;
impl Driver {
    pub(super) fn compositor(&mut self) -> Result<Value> {
        self.launch_sway()?;
        let capabilities: Value =
            serde_json::from_str(&self.run_command("swaymsg", &["-t", "get_version", "-r"])?)?;
        for (key, capability) in [
            ("LUMEN_NATIVE_WINDOW_CONTROLS", "native_window_controls"),
            ("LUMEN_NATIVE_WINDOW_ACTIONS", "native_window_actions"),
            ("LUMEN_UNIFIED_OWNED_HEADERS", "native_window_actions"),
            ("LUMEN_COMPOSITOR_EFFECTS", "compositor_effects"),
        ] {
            self.vars.insert(
                key.into(),
                if capabilities[capability] == true {
                    "1"
                } else {
                    "0"
                }
                .into(),
            );
        }
        self.appearance()?;
        self.start_shell()?;
        Ok(capabilities)
    }
    pub(super) fn launch_sway(&mut self) -> Result<()> {
        let mut config = String::from(
            "output HEADLESS-1 resolution 1440x1000\nxwayland disable\ndefault_border none\nfor_window \
                [app_id=\"org.quickshell\"] floating enable\n",
        );
        config.push_str(&format!(
            "output HEADLESS-1 bg {} fill\n",
            serde_json::to_string(&self.assets.join("wallpaper.png").display().to_string())?
        ));
        if self.opt.effects {
            config.push_str("corner_radius 12\nshadows enable\nshadow_blur_radius 28\nanimation_duration_ms 0\nblur \
                enable\nblur_xray disable\nlayer_effects \"lumen-dock\" \"blur enable; blur_ignore_transparent enable; \
                corner_radius 0\"\nlayer_effects \"lumen-menu-popup\" \"blur enable; blur_ignore_transparent \
                enable\"\n");
        }
        if self.opt.window_visuals {
            config.push_str("default_floating_border normal 1\n");
        }
        let conf = self.run.join("sway.conf");
        write(&conf, config)?;
        let sway = resolve_command(&self.opt.sway, self.vars.get("PATH").ok_or("PATH missing")?)?;
        let conf_text = conf.to_str().ok_or("Non-UTF8 sway config")?;
        let mut args = vec!["--unsupported-gpu"];
        if self.opt.effects {
            args.push("-d");
        }
        args.extend_from_slice(&["-c", conf_text]);
        self.launch(&sway, &args, "sway")?;
        let sock = wait("Sway IPC", || {
            first_file(&self.runtime, "sway-ipc", ".lock")
        })?;
        let display = wait("Wayland display", || {
            first_file(&self.runtime, "wayland-", ".lock")
        })?;
        self.vars
            .insert("SWAYSOCK".into(), sock.display().to_string());
        self.vars.insert(
            "WAYLAND_DISPLAY".into(),
            display
                .file_name()
                .ok_or("Display name missing")?
                .to_string_lossy()
                .into(),
        );
        Ok(())
    }
    fn appearance(&mut self) -> Result<()> {
        let palettes = read_json(
            &self
                .assets
                .parent()
                .ok_or("Assets parent missing")?
                .join("appearance/palette.json"),
        )?;
        let appearance = if env::var_os("LUMEN_RELEASE_CAPTURE").is_some() {
            self.run.join("state/lumen-desktop/appearance.json")
        } else {
            self.run.join("appearance.json")
        };
        fs::create_dir_all(appearance.parent().ok_or("Appearance parent missing")?)?;
        save_json(
            &appearance,
            &json!({"font":palettes["font"],"palette":palettes[&self.opt.theme],
                    "preferences":{"mode":self.opt.theme,"reduceMotion":true},
                    "menuBarPreferences":if env::var_os("LUMEN_RELEASE_CAPTURE").is_some(){
                        read_json(&self.run.join("review-settings.json"))?["menuBar"].clone()}else{Value::Null}}),
        )?;
        self.vars.insert(
            "LUMEN_APPEARANCE_STATE".into(),
            appearance.display().to_string(),
        );
        Ok(())
    }
    fn start_shell(&mut self) -> Result<()> {
        let jobs = PathBuf::from(
            self.vars
                .get("LUMEN_FILE_JOBS_BIN")
                .ok_or("Pinned File Jobs binary missing")?,
        );
        require(jobs.is_file(), "Pinned File Jobs binary unavailable")?;
        self.launch(&jobs, &["serve"], "file-jobs")?;
        self.wait_for("File Jobs service", || {
            Ok(self.runtime.join("lumen-file-operations.sock").exists())
        })?;
        let assets = self
            .assets
            .to_str()
            .ok_or("Non-UTF8 shell path")?
            .to_owned();
        self.launch(Path::new("quickshell"), &["-p", &assets], "shell")?;
        self.keyboard
            .replace(Some(keyboard::PhysicalKeyboard::start(
                Path::new(env!("LUMEN_SMOKE_KEYBOARD")),
                &self.vars,
                &self.run.join("keyboard.log"),
            )?));
        if let Err(error) =
            self.wait_for("shell status", || Ok(self.ipc_json("status", &[]).is_ok()))
        {
            self.save_failure();
            return Err(error);
        }
        Ok(())
    }
}
