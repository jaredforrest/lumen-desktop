use super::*;
impl Native {
    pub(super) fn provider_history_reopen(
        &mut self,
        original: &Value,
        source_hash: &str,
        saved: &Value,
        recovery: &Value,
    ) -> Result<()> {
        let previous = self.facts["native"].clone();
        let index = self.request_discard(&previous)?;
        self.await_discard(index)?;
        self.retire_provider(index, source_hash)?;
        let reopened = self.relaunch_provider(&previous)?;
        self.connect_provider()?;
        self.provider_history_same(original, source_hash)?;
        let rows = self.verify_reopened_rows(saved, recovery)?;
        self.provider_history_same(original, source_hash)?;
        self.set_fact("providerHistoryReopen",
            json!({"previous":previous,"current":{"conId":self.window["id"],"pid":self.pid,
                    "profileWrapperPid":self.processes[reopened].0.id(),"controlPort":self.port,"source":self.source},
                    "persisted":rows,"controlFrames":self.control.as_ref().ok_or("Reopened controller unavailable")?
                    .frames}));
        self.checks.push("After verified physical document discard and owned process shutdown, an independent native \
            provider reopens source and browses retained captured and recovery versions".into());
        Ok(())
    }
    fn verify_reopened_rows(&mut self, saved: &Value, recovery: &Value) -> Result<Vec<Value>> {
        self.provider_history_open()?;
        let rows = self.provider_history_state()?["rows"]
            .as_array()
            .ok_or("Reopened provider rows missing")?
            .clone();
        ensure(
            rows.iter().any(|r| r["id"] == saved["id"])
                && rows.iter().any(|r| r["id"] == recovery["id"]),
            "Provider reopen lost stable retained identities",
        )?;
        self.provider_history_select(
            rows.iter()
                .find(|r| r["id"] == recovery["id"])
                .ok_or("Reopened provider recovery missing")?,
        )?;
        self.provider_history_recovery()?;
        self.screenshot("provider-history-process-reopened.png")?;
        self.provider_history_close()?;
        Ok(rows)
    }
    fn request_discard(&mut self, previous: &Value) -> Result<usize> {
        let wrapper = previous["profileWrapperPid"]
            .as_u64()
            .ok_or("Captured wrapper PID")? as u32;
        let index = self
            .processes
            .iter()
            .position(|child| child.0.id() == wrapper)
            .ok_or("Captured provider process missing")?;
        self.kill_window()?;
        wait("actual dirty native provider close asks", || {
            let ui = self.app_ui()?;
            Ok((if self.options.app == "sheet" {
                ui["dialog"]["name"] == "saveChanges"
            } else {
                ui["dialog"] == "quit"
            })
            .then_some(()))
        })?;
        self.provider_history_click("Don't Save", true, &["p", "r"])?;
        Ok(index)
    }
    fn await_discard(&mut self, index: usize) -> Result<()> {
        let title = self
            .source
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Captured source title")?
            .to_owned();
        let discarded = wait(
            "physical provider discard releases captured document",
            || {
                if let Some(status) = self.processes[index].0.try_wait()? {
                    ensure(
                        status.success(),
                        "Provider failed during physical document discard",
                    )?;
                    return Ok(Some(json!({"processExited":true,"status":status.code()})));
                }
                let ui = self.app_ui()?;
                let docs = ui["documents"]
                    .as_array()
                    .ok_or("Provider document list unavailable after discard")?;
                let retained = docs
                    .iter()
                    .any(|d| d["title"] == title || d["dirty"] == true);
                let active = if docs.is_empty() {
                    Value::Null
                } else {
                    self.control_command("document.inspect")?
                };
                fs::write(
                    self.out("provider-history-discard-observation.json"),
                    serde_json::to_vec_pretty(&json!({"ui":ui,"active":active}))?,
                )?;
                Ok(
                    (!retained && active["path"] != self.source.display().to_string())
                        .then_some(json!({"processExited":false,"ui":ui,"active":active})),
                )
            },
        )?;
        self.set_fact("providerHistoryPhysicalDiscard", discarded);
        Ok(())
    }
    fn retire_provider(&mut self, index: usize, source_hash: &str) -> Result<()> {
        self.control.take();
        // Document close can retain the provider's empty application window.
        // Reopen proof deliberately retires this owned process group after a
        // verified physical discard; it does not claim application-close parity.
        self.processes[index].stop();
        ensure(
            self.processes[index].0.try_wait()?.is_some(),
            "Owned first provider was not reaped",
        )?;
        wait("retired provider native window disappears", || {
            Ok(self.native()?.is_none().then_some(()))
        })?;
        ensure(
            sha(&self.source)? == source_hash,
            "Physical discard changed source bytes",
        )?;
        Ok(())
    }
    fn relaunch_provider(&mut self, previous: &Value) -> Result<usize> {
        self.port = 34218;
        self.env.insert(
            format!("{}_CONTROL_PORT", self.options.name().to_uppercase()),
            self.port.to_string(),
        );
        let app = self.options.app_binary().display().to_string();
        let source = self.source.display().to_string();
        let reopened = self.launch(&app, &[&source], "provider-history-reopened", false)?;
        wait("fresh provider private listener", || {
            Ok(self.listener().then_some(()))
        })?;
        self.window = wait("fresh provider native identity", || {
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
    fn connect_provider(&mut self) -> Result<()> {
        let source = self.source.display().to_string();
        self.control = Some(Control::start(
            &[
                self.options.cli().display().to_string(),
                "mcp".into(),
                "--connect".into(),
                self.port.to_string(),
            ],
            &self.out("provider-history-reopened-control.log"),
            Some(&self.env),
        )?);
        self.control
            .as_mut()
            .ok_or("Reopened controller unavailable")?
            .initialize()?;
        ensure(
            self.control_command("document.inspect")?["path"] == source,
            "Reopened controller is not bound to original source",
        )?;
        self.command(
            "swaymsg",
            &[&format!("[con_id={}]", self.window["id"]), "focus"],
        )?;
        Ok(())
    }
}
