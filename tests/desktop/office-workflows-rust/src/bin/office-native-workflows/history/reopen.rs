use super::*;
impl Native {
    pub(super) fn history_process_reopen(
        &mut self,
        original: &Value,
        source_hash: &str,
        saved: &Value,
        recovery: &Value,
    ) -> Result<()> {
        let previous = self.facts["native"].clone();
        self.discard_provider(&previous, source_hash)?;
        let reopened = self.launch_provider(&previous)?;
        self.reconnect_writer()?;
        self.history_same(original, source_hash)?;
        self.history_open()?;
        let rows = self.history_state()?["rows"]
            .as_array()
            .ok_or("Reopened history rows")?
            .clone();
        ensure(
            rows.iter().any(|row| row["id"] == saved["id"])
                && rows.iter().any(|row| row["id"] == recovery["id"]),
            "Process reopen lost stable captured versions",
        )?;
        self.history_select(
            rows.iter()
                .find(|row| row["id"] == recovery["id"])
                .ok_or("Reopened recovery version")?,
        )?;
        self.history_recovery_preview()?;
        self.screenshot("history-process-reopened.png")?;
        self.history_close()?;
        self.history_same(original, source_hash)?;
        self.set_fact("historyReopen", json!({"previous":previous,"current":{"conId":self.window["id"],"pid":self.pid,
                    "profileWrapperPid":self.processes[reopened].0.id(),"controlPort":self.port,"source":self.source},
                    "persisted":rows,"controlFrames":self.control.as_ref().ok_or("Reopened controller unavailable")?
                    .frames}));
        self.checks.push("Independent native provider process reopens original source and browses persistent captured \
            and pre-restore versions".into());
        Ok(())
    }
    fn discard_provider(&mut self, previous: &Value, source_hash: &str) -> Result<()> {
        let wrapper = previous["profileWrapperPid"]
            .as_u64()
            .ok_or("Captured provider wrapper")? as u32;
        let index = self
            .processes
            .iter()
            .position(|child| child.0.id() == wrapper)
            .ok_or("Captured provider wrapper missing")?;
        self.key(&["-M", "ctrl", "-k", "w", "-m", "ctrl"])?;
        wait("actual dirty close asks before exit", || {
            Ok((self.app_ui()?["dialog"]["dialog"] == "saveChanges").then_some(()))
        })?;
        self.history_click("Don't Save", true, &["p", "r"])?;
        wait("physical explicit discard closes first provider", || {
            Ok(self.processes[index].0.try_wait()?.map(|_| ()))
        })?;
        self.control.take();
        ensure(
            sha(&self.source)? == source_hash,
            "Discard changed saved source",
        )?;
        Ok(())
    }
    fn launch_provider(&mut self, previous: &Value) -> Result<usize> {
        self.port = 34218;
        self.env
            .insert("WORDCRAFT_CONTROL_PORT".into(), self.port.to_string());
        let app = self.options.writer.display().to_string();
        let source = self.source.display().to_string();
        let reopened = self.launch(&app, &[&source], "history-reopened", false)?;
        wait("fresh reopened private listener", || {
            Ok(self.listener().then_some(()))
        })?;
        self.window = wait("fresh native identity after process reopen", || {
            Ok(self
                .native()?
                .filter(|window| window["pid"] != previous["pid"]))
        })?;
        self.pid = self.window["pid"].as_i64().ok_or("Reopened native PID")?;
        ensure(
            self.processes[reopened].0.try_wait()?.is_none(),
            "Reopened provider wrapper exited",
        )?;
        Ok(reopened)
    }
    fn reconnect_writer(&mut self) -> Result<()> {
        let source = self.source.display().to_string();
        self.control = Some(Control::start(
            &[
                self.options.cli().display().to_string(),
                "mcp".into(),
                "--connect".into(),
                format!("127.0.0.1:{}", self.port),
            ],
            &self.out("history-reopened-control.log"),
            Some(&self.env),
        )?);
        self.control
            .as_mut()
            .ok_or("Reopened control")?
            .initialize()?;
        ensure(
            self.control_command("file.info")?["path"] == source,
            "Reopened controller is not bound to source",
        )?;
        self.command(
            "swaymsg",
            &[&format!("[con_id={}]", self.window["id"]), "focus"],
        )?;
        Ok(())
    }
}
