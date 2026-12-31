use super::*;
impl Native {
    pub(super) fn app_ui(&mut self) -> Result<Value> {
        if self.options.app == "writer" {
            self.tool("ui_inspect", None)
        } else if self.options.app == "slides" {
            self.tool("call_app", Some(json!({"method":"ui.inspect"})))
        } else {
            Ok(serde_json::from_str(&self.command(
                self.options.cli().to_str().ok_or("CLI path")?,
                &["send", &self.port.to_string(), "ui.inspect", "{}"],
            )?)?)
        }
    }
    pub(super) fn dirty_close_probe(&mut self) -> Result<()> {
        let expected = sha(&self.source)?;
        let marker = "Unsaved provider close fixture";
        ensure(
            self.native()?
                .as_ref()
                .is_some_and(|n| n["id"] == self.window["id"]),
            "Native close target changed",
        )?;
        self.edit_for_close(marker)?;
        let before = self.control_command("document.inspect")?;
        ensure(
            before["dirty"] == true && sha(&self.source)? == expected,
            "Dirty close probe changed source",
        )?;
        self.set_fact("closeProbeBefore", before);
        self.kill_window()?;
        thread::sleep(Duration::from_millis(300));
        let state = json!({"wrapperExit": self.processes.last_mut().and_then(|p|p.0.try_wait().ok().flatten()).map(
                    |s|s.code()), "capturedNativePidPresent": Path::new(&format!("/proc/{}", self.pid)).exists(),
                "capturedWindowPresent": self.native()?.is_some()});
        self.set_fact("closeProbeProcessState", state);
        self.record_close_response()?;
        let ui = self.app_ui()?;
        self.set_fact("closeProbeUi", ui);
        self.set_fact("closeProbeTree", self.tree()?);
        self.set_fact("exploratoryCloseProbe", json!(true));
        ensure(
            sha(&self.source)? == expected,
            "Close probe changed saved source",
        )?;
        self.screenshot("close-probe.png")?;
        Ok(())
    }
    fn edit_for_close(&mut self, marker: &str) -> Result<()> {
        if self.options.app == "sheet" {
            self.pointer_events(156.0, 289.0, &["p", "r"])?;
            wait("captured dirty-close cell selected", || {
                Ok((self.control_command("document.inspect")?["activeCell"] == "C2").then_some(()))
            })?;
            self.key(&["--", marker])?;
            self.key(&["-k", "Return"])?;
            let value = wait("dirty close cell acknowledged", || {
                let value = self.tool("get_cell", Some(json!({"cell":"Summary!C2"})))?;
                Ok(serde_json::to_string(&value)?
                    .contains(marker)
                    .then_some(value))
            })?;
            self.set_fact("closeProbeDirtyCell", value);
        } else {
            self.pointer_events(520.0, 320.0, &["p", "r", "p", "r"])?;
            self.key(&["-k", "End"])?;
            self.key(&["--", marker])?;
            let value = wait("dirty close slide acknowledged", || {
                let value = self.tool("inspect_slide", Some(json!({"index":0})))?;
                Ok(serde_json::to_string(&value)?
                    .contains(marker)
                    .then_some(value))
            })?;
            self.set_fact("closeProbeDirtySlide", value);
        }
        Ok(())
    }
    pub(super) fn verify_release(
        &mut self,
        expected: &str,
        marker: &str,
        outcome: &str,
        label: &str,
        failure: &str,
    ) -> Result<()> {
        wait(label, || {
            if self.native()?.is_none() {
                return Ok(Some(()));
            }
            Ok((self.control_command("document.inspect")?["path"]
                != self.source.display().to_string())
            .then_some(()))
        })?;
        let persisted = serde_json::to_string(&self.inspect()?)?;
        ensure(
            if outcome == "discard" {
                sha(&self.source)? == expected && !persisted.contains(marker)
            } else {
                sha(&self.source)? != expected && persisted.contains(marker)
            },
            failure,
        )?;
        self.set_fact("nativeCloseCompleted", json!(true));
        Ok(())
    }
}
impl Native {
    fn record_close_response(&mut self) -> Result<()> {
        match self.control_command("document.inspect") {
            Ok(value) => self.set_fact("closeProbeAfter", value),
            Err(_) => {
                self.set_fact(
                    "closeProbeDocumentInspection",
                    json!("refused_after_close_request_cause_unconfirmed"),
                );
                let frame = self
                    .control
                    .as_ref()
                    .and_then(|c| c.frames.last())
                    .cloned()
                    .unwrap_or(Value::Null);
                self.set_fact("closeProbeRefusal", frame);
            }
        }
        Ok(())
    }
}
