use super::*;

impl Harness {
    pub(super) fn reader_state(&self, fixture: &Path) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc(
            fixture,
            "readerFixture",
            "state",
        )?)?)
    }
    pub(super) fn reader_ipc(&self, fixture: &Path, method: &str) -> Result<()> {
        self.ipc(fixture, "readerFixture", method)?;
        Ok(())
    }
    pub(super) fn speech_messages(&self, tool: &Path, protocol: &Path) -> Result<Vec<Value>> {
        let command = vec![
            tool.display().to_string(),
            "messages".into(),
            protocol.display().to_string(),
        ];
        Ok(serde_json::from_str(&self.call(&command)?)?)
    }
    pub(super) fn utterances(&self, tool: &Path) -> Result<Vec<String>> {
        let command = vec![
            tool.display().to_string(),
            "utterances".into(),
            self.opt.output.join("orca-debug.log").display().to_string(),
        ];
        Ok(serde_json::from_str(&self.call(&command)?)?)
    }
    pub(super) fn spoken(
        &self,
        tool: &Path,
        protocol: &Path,
        needle: &str,
        after: usize,
    ) -> Result<bool> {
        Ok(self
            .speech_messages(tool, protocol)?
            .iter()
            .skip(after)
            .any(|message| {
                message["plainText"]
                    .as_str()
                    .is_some_and(|v| v.contains(needle))
            }))
    }
}
