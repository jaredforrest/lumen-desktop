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
        self.vars.extend(display_environment(&self.runtime)?);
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

// Sway IPC needs an absolute path. Wayland resolves its socket relative to
// XDG_RUNTIME_DIR. Wait for each independently and skip both kinds of lock.
fn display_environment(runtime: &Path) -> Result<[(String, String); 2]> {
    let socket = |label: &str, prefix: &str| wait(label, || first_file(runtime, prefix, ".lock"));
    let ipc = socket("Sway IPC", "sway-ipc")?;
    let display = socket("Wayland display", "wayland-")?;
    let name = display.file_name().ok_or("Display name missing")?;
    Ok([
        ("SWAYSOCK".into(), ipc.display().to_string()),
        (
            "WAYLAND_DISPLAY".into(),
            name.to_string_lossy().into_owned(),
        ),
    ])
}

#[test]
fn ipc_path_and_relative_wayland_display() -> Result<()> {
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let dir = env::temp_dir().join(format!("smoke-display-{}-{nonce}", std::process::id()));
    fs::create_dir(&dir)?;
    let files = [
        "sway-ipc.lock",
        "wayland-0.lock",
        "wayland-1",
        "sway-ipc.1.sock",
    ];
    for name in files {
        File::create(dir.join(name))?;
    }
    let endpoints = display_environment(&dir);
    for name in files {
        fs::remove_file(dir.join(name))?;
    }
    fs::remove_dir(&dir)?;
    let env = BTreeMap::from(endpoints?);
    assert_eq!(
        env["SWAYSOCK"],
        dir.join("sway-ipc.1.sock").display().to_string()
    );
    assert_eq!(env["WAYLAND_DISPLAY"], "wayland-1");
    Ok(())
}
