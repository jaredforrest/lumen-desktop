use super::*;

impl Native {
    pub(super) fn start_browser(&mut self) -> Result<()> {
        self.prepare_profile()?;
        let origin = self.server.as_ref().unwrap().origin().to_string();
        self.open_browser(&origin)?;
        self.attach_page(&origin)?;
        self.verify_main_frame()?;
        self.start_input()
    }
    pub(super) fn prepare_profile(&mut self) -> Result<()> {
        let home = PathBuf::from(self.env.get("HOME").ok_or("HOME")?);
        self.profile = home.join("browser-profile");
        self.downloads = home.join("Downloads");
        fs::create_dir(&self.downloads)?;
        fs::write(
            Path::new(self.env.get("XDG_CONFIG_HOME").ok_or("XDG_CONFIG_HOME")?)
                .join("user-dirs.dirs"),
            format!("XDG_DOWNLOAD_DIR=\"{}\"\n", self.downloads.display()),
        )?;
        self.server = Some(FixtureServer::start()?);
        if let Some(manifest) = self.opt.portal_tools.clone() {
            let mut provider_env = self.env.clone();
            let desktop = provider_env.get("XDG_CURRENT_DESKTOP").cloned();
            let mut facts =
                crate::presentation::start_preserving_client(&mut provider_env, |environment| {
                    portal::start(environment, &manifest, self)
                })?;
            facts["clientDesktop"] = json!(desktop);
            self.env = provider_env;
            self.verify_portal(&mut facts, &manifest)?;
            save(&self.out.join("portal-providers.json"), &facts)?;
            self.portal_facts = Some(facts);
        }
        Ok(())
    }
    pub(super) fn open_browser(&mut self, origin: &str) -> Result<()> {
        let invoke = self.call(&[
            "lumen-browser-invocation".into(),
            self.opt.browser.display().to_string(),
            self.profile.display().to_string(),
            format!("{origin}/page"),
            "normal".into(),
            if matches!(self.opt.workflow, Workflow::Permissions | Workflow::Library) {
                "true"
            } else {
                "false"
            }
            .into(),
        ])?;
        self.command = invoke
            .split('\0')
            .filter(|v| !v.is_empty())
            .map(str::to_string)
            .collect();
        ensure(!self.command.is_empty(), "Browser invocation empty")?;
        let mut browser_env = self.env.clone();
        if self.opt.trace_wayland {
            browser_env.insert("WAYLAND_DEBUG".into(), "client".into());
        }
        self.browser = Some(PipeTransport::start(
            &self.command,
            &browser_env,
            &self.out.join("browser.log"),
        )?);
        self.version = self.browser.as_mut().unwrap().request(
            "Browser.getVersion",
            json!({}),
            None,
            Duration::from_secs(10),
        )?;
        self.inventory = Inventory::new(self.version.clone())?;
        Ok(())
    }
    pub(super) fn attach_page(&mut self, origin: &str) -> Result<()> {
        let url = format!("{origin}/page");
        self.target = wait("synthetic page target", Duration::from_secs(15), || {
            Ok(self
                .targets()?
                .into_iter()
                .find(|target| target["url"] == url))
        })?;
        self.session = self.cdp(
            "Target.attachToTarget",
            json!({"targetId":self.target["targetId"],"flatten":true}),
            None,
        )?["sessionId"]
            .as_str()
            .ok_or("session id")?
            .into();
        self.wait_eval(
            "document.title",
            json!("Fixture browser workflow"),
            "painted document title",
        )?;
        Ok(())
    }
    pub(super) fn verify_main_frame(&mut self) -> Result<()> {
        self.main = self.wait_window(
            |node| {
                node["name"]
                    .as_str()
                    .is_some_and(|name| name.contains("Fixture browser workflow"))
            },
            "actual browser native window",
        )?;
        save(&self.out.join("main-tree.json"), &self.tree()?)?;
        ensure(
            self.main["lumen_relationships"]["parent"].is_null(),
            "Main browser parent wrong",
        )?;
        ensure(
            self.main["border"] == "normal"
                && self.main["deco_rect"]["height"].as_i64().unwrap_or(0) > 0,
            "Main browser frame wrong",
        )?;
        let preferences: Value =
            serde_json::from_str(&text(&self.profile.join("Default/Preferences"))?)?;
        ensure(
            preferences["browser"]["custom_chrome_frame"] == false,
            "Production native frame preference missing",
        )?;
        self.checks.push(
            "Actual pinned retained browser opened private synthetic page with production native-frame preference"
                .into());
        Ok(())
    }
    pub(super) fn start_input(&mut self) -> Result<()> {
        self.keyboard = Some(PhysicalKeyboard::start(
            &self.opt.keyboard_tool,
            &self.env,
            &self.out.join("keyboard.log"),
        )?);
        let mut pointer = self.command(&self.opt.pointer_tool);
        pointer
            .args(["pointer", "move", "0", "0"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        unsafe {
            pointer.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        self.pointer = Some(Managed(pointer.spawn()?));
        thread::sleep(Duration::from_millis(200));
        Ok(())
    }
}
