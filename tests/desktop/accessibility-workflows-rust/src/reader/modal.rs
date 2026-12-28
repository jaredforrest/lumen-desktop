use super::*;

impl Harness {
    pub(super) fn open_modal(
        &mut self,
        tool: &std::path::Path,
        fixture: &std::path::Path,
        protocol: &std::path::Path,
    ) -> Result<()> {
        self.reader_ipc(fixture, "restore")?;
        wait("fresh query on launcher return", || {
            Ok((self.reader_state(fixture)?["query"] == "").then_some(()))
        })?;
        self.reader_ipc(fixture, "modalShow")?;
        wait("production confirmation visible", || {
            Ok((self.reader_state(fixture)?["modal"] == true).then_some(()))
        })?;
        wait("modal context before initial cancel speech", || {
            Ok((self.spoken(tool, protocol, "Restart confirmation", 0)?
                && self.spoken(tool, protocol, "Cancel", 0)?)
            .then_some(()))
        })?;
        self.call(&["wtype".into(), "-k".into(), "Tab".into()])?;
        wait("modal keyboard restart speech", || {
            Ok(self
                .spoken(tool, protocol, "Restart button", 0)?
                .then_some(()))
        })?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn await_error(
        &mut self,
        tool: &std::path::Path,
        fixture: &std::path::Path,
        protocol: &std::path::Path,
    ) -> Result<()> {
        self.call(&["wtype".into(), "-k".into(), "Return".into()])?;
        wait("real actionable modal error", || {
            Ok(self.reader_state(fixture)?["error"]
                .as_str()
                .is_some_and(|v| !v.is_empty())
                .then_some(()))
        })?;
        wait("modal actionable error speech", || {
            Ok(self
                .spoken(tool, protocol, "Simulated restart failure", 0)?
                .then_some(()))
        })?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn check_continuation(
        &mut self,
        tool: &std::path::Path,
        protocol: &std::path::Path,
        a11y: &Connection,
        checks: &mut Vec<String>,
    ) -> Result<()> {
        self.call(&["wtype".into(), "-k".into(), "Return".into()])?;
        thread::sleep(Duration::from_secs(2));
        let error_messages = self
            .speech_messages(tool, protocol)?
            .iter()
            .filter(|message| {
                message["plainText"]
                    .as_str()
                    .is_some_and(|v| v.contains("Simulated restart failure"))
            })
            .count();
        ensure(
            error_messages == 1,
            "Unchanged error was repeatedly announced",
        )?;
        let continuation = wait("original restart control", || {
            self.find_named(a11y, "Restart")
        })?;
        ensure(
            self.state_has(&continuation, 12)?,
            "Announcement stole keyboard focus",
        )?;
        checks
            .push("actionable error is announced once without focus steal or idle repeats".into());
        Ok(())
    }
}

impl Harness {
    pub(super) fn return_to_search(
        &mut self,
        tool: &std::path::Path,
        fixture: &std::path::Path,
        protocol: &std::path::Path,
        checks: &mut Vec<String>,
        query: &(String, String),
    ) -> Result<()> {
        let return_checkpoint = self.speech_messages(tool, protocol)?.len();
        self.call(&["wtype".into(), "-k".into(), "Escape".into()])?;
        wait("physical modal cancel", || {
            Ok((self.reader_state(fixture)?["modal"] == false).then_some(()))
        })?;
        wait("actual opener focus return", || {
            Ok(self.state_has(query, 12)?.then_some(()))
        })?;
        wait("reader speaks restored opener", || {
            Ok(self
                .spoken(
                    tool,
                    protocol,
                    "Search applications, files, actions and clipboard history",
                    return_checkpoint,
                )?
                .then_some(()))
        })?;
        let state = self.reader_state(fixture)?;
        ensure(
            state["launched"]
                .as_array()
                .is_some_and(|rows| rows.is_empty())
                && state["restartAttempts"] == 2,
            "Modal caused an unintended action",
        )?;
        checks.push("production modal context error and keyboard cancellation are spoken without final action".into());
        Ok(())
    }
}
