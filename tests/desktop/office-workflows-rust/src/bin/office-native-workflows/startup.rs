use super::*;
impl Native {
    pub(super) fn start(&mut self) -> Result<String> {
        let before = self.create_document()?;
        self.compositor()?;
        self.providers()?;
        let source = self.launch_app()?;
        self.focus_app()?;
        self.bind_control(&source)?;
        self.checks.push(
            "Installed profile wrapper, exact native PID/conId and private live document agree"
                .into(),
        );
        Ok(before)
    }
    fn create_document(&mut self) -> Result<String> {
        let corpus = corpus::create()?;
        let actions = match self.options.app.as_str() {
            "writer" => &corpus.writer,
            "sheet" => &corpus.grid,
            _ => &corpus.deck,
        };
        let mut args = vec!["run".to_owned()];
        for (name, params) in actions {
            args.extend([
                "--cmd".into(),
                format!("{name}={}", serde_json::to_string(params)?),
            ]);
        }
        args.extend([
            if self.options.app == "sheet" {
                "--out".into()
            } else {
                "--save".into()
            },
            self.source.display().to_string(),
        ]);
        let log = File::create(self.out("create.log"))?;
        let status = Command::new(self.options.cli())
            .args(&args)
            .env_clear()
            .envs(&self.env)
            .stdout(log.try_clone()?)
            .stderr(log)
            .status()?;
        ensure(
            status.success(),
            "Installed provider corpus creation failed",
        )?;
        ensure(
            formats::package_kind(&self.source) == self.options.extension(),
            "Native source container mismatch",
        )?;
        let before = sha(&self.source)?;
        self.set_fact("originalSha256", json!(before));
        Ok(before)
    }
    fn launch_app(&mut self) -> Result<String> {
        let app = self.options.app_binary().display().to_string();
        let name = self.options.name();
        let source = self.source.display().to_string();
        self.launch(&app, &[&source], name, false)?;
        self.window = wait("exact profile child maps a native window", || self.native())?;
        self.pid = self.live_pid()?.ok_or("Native PID missing")?;
        ensure(
            self.window["pid"] == self.pid,
            "Profile PID differs from native window",
        )?;
        let stat = fs::read_to_string(format!("/proc/{}/stat", self.pid))?;
        let process_start = stat
            .rsplit_once(") ")
            .ok_or("Process stat malformed")?
            .1
            .split_whitespace()
            .nth(19)
            .ok_or("Process start missing")?
            .to_owned();
        let executable = fs::read_link(format!("/proc/{}/exe", self.pid))?;
        self.set_fact("native",json!({"conId":self.window["id"],"pid":self.pid,"processStart":process_start,
                    "executable":executable,"profileWrapperPid":self.processes.last().ok_or("Provider process")?
                    .0.id()}));
        Ok(source)
    }
    fn focus_app(&mut self) -> Result<()> {
        self.command(
            "swaymsg",
            &[&format!("[con_id={}]", self.window["id"]), "focus"],
        )?;
        wait("captured native focus", || {
            let tree = self.tree()?;
            let mut all = Vec::new();
            nodes(&tree, &mut all);
            Ok(all
                .iter()
                .any(|node| node["id"] == self.window["id"] && node["focused"] == true)
                .then_some(()))
        })?;
        wait("private live provider listener", || {
            Ok(self.listener().then_some(()))
        })?;
        Ok(())
    }
    fn bind_control(&mut self, source: &str) -> Result<()> {
        let target = if self.options.app == "writer" {
            format!("127.0.0.1:{}", self.port)
        } else {
            self.port.to_string()
        };
        self.control = Some(Control::start(
            &[
                self.options.cli().display().to_string(),
                "mcp".into(),
                "--connect".into(),
                target,
            ],
            &self.out("control.log"),
            Some(&self.env),
        )?);
        let initialize = self
            .control
            .as_mut()
            .ok_or("Control unavailable")?
            .initialize()?;
        self.set_fact("initialize", initialize);
        let initial = self.control_command(if self.options.app == "writer" {
            "file.info"
        } else {
            "document.inspect"
        })?;
        self.set_fact("initialLiveDocument", initial.clone());
        let initial_text = serde_json::to_string(&initial)?;
        ensure(
            if self.options.app == "writer" {
                initial_text.contains(source)
            } else if self.options.app == "sheet" {
                initial_text.contains("Summary")
            } else {
                initial_text.contains("Synthetic title")
            },
            "Live controller returned an unbound model",
        )?;
        Ok(())
    }
}
