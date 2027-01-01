use super::*;
impl Driver {
    pub(super) fn review_providers(&mut self) -> Result<()> {
        let mut defaults: Value =
            serde_json::from_str(&self.run_command("lumen-nix-settings", &["read"])?)?;
        defaults["notifications"]["preview"] = json!("always");
        defaults["appearance"]["mode"] = json!(self.opt.theme);
        defaults["menuBar"]["hourCycle"] = json!("12");
        let settings = self.run.join("review-settings.json");
        save_json(&settings, &defaults)?;
        self.vars.insert(
            "LUMEN_REVIEW_SETTINGS".into(),
            settings.display().to_string(),
        );
        let helper = resolve_command(
            Path::new("lumen-fixture-settings"),
            self.vars.get("PATH").ok_or("PATH missing")?,
        )?;
        symlink(&helper, self.run.join("bin/lumen-nix-settings"))?;
        symlink(&helper, self.run.join("bin/lumen-system-controls"))?;
        symlink(&helper, self.run.join("bin/lumen-display-settings"))?;
        symlink(&helper, self.run.join("bin/lumen-nearby-sharing"))?;
        symlink(&helper, self.run.join("bin/desktop-network-diagnose"))?;
        symlink(&helper, self.run.join("bin/lumen-privacy-status"))?;
        symlink(&helper, self.run.join("bin/lumen-portal-permissions"))?;
        self.vars.insert(
            "LUMEN_NEARBY_SHARING_PROVIDER".into(),
            helper.display().to_string(),
        );
        self.vars.insert(
            "LUMEN_NIX_SETTINGS_BIN".into(),
            helper.display().to_string(),
        );
        self.vars
            .insert("LUMEN_REVIEW_POPULATED".into(), "1".into());
        self.vars.insert(
            "LUMEN_NEARBY_SHARING_ICON".into(),
            env::var("LUMEN_REVIEW_SHARING_ICON").unwrap_or_default(),
        );
        self.vars.insert(
            "LUMEN_SEARCH_ROOTS".into(),
            json!([
                self.run.join("Documents").display().to_string(),
                self.run.join("Studio").display().to_string()
            ])
            .to_string(),
        );
        self.review_settings()?;
        self.audio()
    }
    fn review_settings(&self) -> Result<()> {
        if let Some(binary) = env::var_os("LUMEN_REVIEW_GSETTINGS_BIN") {
            let binary = PathBuf::from(binary);
            require(
                binary.starts_with("/nix/store") && binary.is_file(),
                "Immutable settings backend required",
            )?;
            symlink(binary, self.run.join("bin/gsettings"))?;
        }
        let appearance = PathBuf::from(
            env::var_os("LUMEN_REVIEW_APPEARANCE_BIN")
                .ok_or("Pinned review appearance runtime missing")?,
        );
        require(
            appearance.starts_with("/nix/store") && appearance.is_file(),
            "Immutable appearance runtime required",
        )?;
        symlink(appearance, self.run.join("bin/lumen-appearance"))?;
        if let Some(bundle) = env::var_os("LUMEN_REVIEW_SHORTCUT_BUNDLE") {
            let bundle = read_json(Path::new(&bundle))?;
            let config = self.run.join("config/lumen-desktop");
            fs::create_dir_all(&config)?;
            for (key, name) in [
                ("registry", "shortcuts.json"),
                ("editor", "shortcut-editor.json"),
            ] {
                fs::copy(
                    bundle[key].as_str().ok_or("Missing shortcut fixture")?,
                    config.join(name),
                )?;
            }
        }
        Ok(())
    }
    fn audio(&mut self) -> Result<()> {
        self.vars
            .insert("PIPEWIRE_REMOTE".into(), "lumen-review-audio".into());
        self.vars.insert(
            "PIPEWIRE_RUNTIME_DIR".into(),
            self.runtime.display().to_string(),
        );
        self.vars.insert(
            "PULSE_SERVER".into(),
            format!("unix:{}/absent-pulse", self.runtime.display()),
        );
        let audio = self.run.join("review-audio.conf");
        write(
            &audio,
            r#"
context.properties = { core.daemon = true core.name = lumen-review-audio }
context.spa-libs = { audio.convert.* = audioconvert/libspa-audioconvert support.* = support/libspa-support }
context.modules = [
 { name = libpipewire-module-protocol-native }
 { name = libpipewire-module-spa-node-factory }
 { name = libpipewire-module-client-node }
 { name = libpipewire-module-adapter }
 { name = libpipewire-module-metadata }
 { name = libpipewire-module-access }
]
context.objects = [
 { factory = metadata args = { metadata.name = default metadata.values = [
   { key = default.audio.sink type = "Spa:String:JSON" value = { name = review-speakers } }
   { key = default.audio.source type = "Spa:String:JSON" value = { name = review-microphone } }
 ] } }
 { factory = adapter args = { factory.name = support.null-audio-sink node.name = review-speakers
     node.description = "Studio Speakers" media.class = Audio/Sink
     audio.position = [ FL FR ] } }
 { factory = adapter args = { factory.name = support.null-audio-sink node.name = review-headphones
     node.description = "Studio Headphones" media.class = Audio/Sink
     audio.position = [ FL FR ] } }
 { factory = adapter args = { factory.name = support.null-audio-sink node.name = review-microphone
     node.description = "Studio Microphone" media.class = Audio/Source
     audio.position = [ MONO ] } }
]
"#,
        )?;
        self.launch(
            Path::new("pipewire"),
            &["-c", audio.to_str().ok_or("Audio config path")?],
            "review-audio",
        )?;
        self.wait_for("Private audio socket", || {
            Ok(self.runtime.join("lumen-review-audio").exists())
        })?;
        self.media()
    }
    fn media(&mut self) -> Result<()> {
        if let Some(player) = env::var_os("LUMEN_REVIEW_MPRIS_BIN") {
            self.vars.insert(
                "DBUS_SYSTEM_BUS_ADDRESS".into(),
                self.vars
                    .get("DBUS_SESSION_BUS_ADDRESS")
                    .ok_or("Private review bus missing")?
                    .clone(),
            );
            self.vars
                .insert("LUMEN_REVIEW_BLUETOOTH".into(), "1".into());
            let player = PathBuf::from(player);
            require(
                player.starts_with("/nix/store") && player.is_file(),
                "Immutable media fixture required",
            )?;
            self.vars.insert(
                "LUMEN_MPRIS_CALLS".into(),
                self.run
                    .join("review-media-actions.jsonl")
                    .display()
                    .to_string(),
            );
            self.launch(&player, &[], "review-media")?;
            self.wait_for("Private media source", || {
                Ok(self
                    .run_command(
                        "gdbus",
                        &[
                            "call",
                            "--session",
                            "--dest",
                            "org.lumen.MediaFixture",
                            "--object-path",
                            "/org/lumen/MediaFixture",
                            "--method",
                            "org.lumen.MediaFixture.Add",
                            r#"{"name":"studio","identity":"Studio Music"}"#,
                        ],
                    )
                    .is_ok())
            })?;
            self.run_command("gdbus", &["call","--session","--dest","org.lumen.MediaFixture","--object-path",
                "/org/lumen/MediaFixture","--method","org.lumen.MediaFixture.Configure","studio",
                "{\"PlaybackStatus\":\"Playing\",\"Metadata\":{\
                \"mpris:trackid\":\"/review/track\",\"mpris:length\":240000000,\
                \"xesam:title\":\"Morning Light\",\"xesam:artist\":[\"Studio Sessions\"]}}"])?;
        }
        Ok(())
    }
}
