use super::*;

impl Harness {
    pub(super) fn shortcut(
        &mut self,
        tool: &std::path::Path,
        lock_client: &Option<PathBuf>,
        protocol: &std::path::Path,
    ) -> Result<()> {
        ensure(
            lock_client.is_some(),
            "Reader commands require a private lock peer",
        )?;
        let checkpoint = self.speech_messages(tool, protocol)?.len();
        self.call(&[
            "wtype".into(),
            "-M".into(),
            "logo".into(),
            "-M".into(),
            "ctrl".into(),
            "-k".into(),
            "F8".into(),
            "-m".into(),
            "ctrl".into(),
            "-m".into(),
            "logo".into(),
        ])?;
        let shortcut = self.opt.output.join("shortcut-result.json");
        wait("actual private consumer key dispatch", || {
            Ok(shortcut.metadata().ok().filter(|m| m.len() > 0).map(|_| ()))
        })?;
        ensure(
            serde_json::from_slice::<Value>(&fs::read(&shortcut)?)?["accepted"] == true,
            "Shortcut was not accepted",
        )?;
        wait("typed reader current object", || {
            Ok(self
                .spoken(tool, protocol, "Sentinel Beta", checkpoint)?
                .then_some(()))
        })?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn focus_query(
        &mut self,
        tool: &std::path::Path,
        protocol: &std::path::Path,
        query: &(String, String),
    ) -> Result<()> {
        let checkpoint = self.speech_messages(tool, protocol)?.len();
        self.focus_ref(query)?;
        wait("reader focused owned text", || {
            Ok(self
                .spoken(
                    tool,
                    protocol,
                    "Search applications, files, actions and clipboard history",
                    checkpoint,
                )?
                .then_some(()))
        })?;
        ensure(self.set_caret(query, 0)?, "Could not set query caret")?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn read_all(
        &mut self,
        command: &Path,
        tool: &std::path::Path,
        protocol: &std::path::Path,
    ) -> Result<()> {
        let checkpoint = self.speech_messages(tool, protocol)?.len();
        let (code, result) = self.reader_command(command, "read-all", None)?;
        ensure(
            code == 0 && result["accepted"] == true,
            "Read-all command failed",
        )?;
        wait("typed reader read-all", || {
            Ok(self
                .spoken(tool, protocol, "Sentinel", checkpoint)?
                .then_some(()))
        })?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn cancel(&mut self, command: &Path, protocol: &std::path::Path) -> Result<()> {
        let cancel_offset = fs::metadata(protocol)?.len() as usize;
        let (code, result) = self.reader_command(command, "stop", None)?;
        ensure(
            code == 0 && result["accepted"] == true,
            "Stop command failed",
        )?;
        wait("typed reader cancel transport", || {
            Ok(String::from_utf8_lossy(&fs::read(protocol)?)
                .get(cancel_offset..)
                .filter(|s| s.contains("CANCEL"))
                .map(|_| ()))
        })?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn restore_caret(
        &mut self,
        tool: &std::path::Path,
        protocol: &std::path::Path,
        a11y: &Connection,
        checks: &mut Vec<String>,
        query: &(String, String),
        caret: i32,
    ) -> Result<()> {
        ensure(
            self.set_caret(query, caret)?,
            "Could not restore query caret",
        )?;
        let beta = wait("captured result after reader command", || {
            self.find_named(a11y, "Sentinel Beta")
        })?;
        let checkpoint = self.speech_messages(tool, protocol)?.len();
        self.focus_ref(&beta)?;
        wait("restored production result focus", || {
            Ok(self
                .spoken(tool, protocol, "Sentinel Beta", checkpoint)?
                .then_some(()))
        })?;
        checks.push("typed owned reader commands produce actual current-object/read-all speech and cancel transport"
                .into());
        Ok(())
    }
}

impl Harness {
    pub(super) fn test_commands(
        &mut self,
        tool: &std::path::Path,
        reader_command: &Option<PathBuf>,
        lock_client: &Option<PathBuf>,
        protocol: &std::path::Path,
        a11y: &Connection,
        checks: &mut Vec<String>,
        query: &(String, String),
        caret: i32,
    ) -> Result<()> {
        if let Some(command) = reader_command {
            self.shortcut(tool, lock_client, protocol)?;
            self.focus_query(tool, protocol, query)?;
            self.read_all(command, tool, protocol)?;
            self.cancel(command, protocol)?;
            self.restore_caret(tool, protocol, a11y, checks, query, caret)?;
        }
        Ok(())
    }
}
