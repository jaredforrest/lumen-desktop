use super::*;

impl Fixture {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut cmd = vec![
            "-p",
            self.qml.to_str().ok_or("Non UTF-8 QML")?,
            "ipc",
            "call",
            "fixture",
            method,
        ];
        cmd.extend_from_slice(args);
        self.f.call("quickshell", &cmd)
    }
    pub(super) fn state(&self) -> Result<Value> {
        serde_json::from_str(&self.ipc("status", &[])?).map_err(Into::into)
    }
    pub(super) fn history(&self) -> Result<Value> {
        serde_json::from_str(&self.f.call(&s(&self.cli), &["list"])?).map_err(Into::into)
    }
    pub(super) fn focus(&self, title: &str) -> Result<()> {
        self.f.ipc(&format!("[title=\"^{title}$\"] focus"))
    }
    pub(super) fn pointer(&mut self, text: &str) -> Result<()> {
        let pos = wait(&format!("visible {text} button"), 12, || {
            let v: Value = serde_json::from_str(&self.ipc("button", &[text])?)?;
            Ok((v["visible"] == true && v["enabled"] == true).then_some(v))
        })?;
        self.f.ipc(&format!(
            "seat seat0 cursor set {} {}",
            round(number(&pos, "x")?),
            round(number(&pos, "y")?)
        ))?;
        fs::write(
            self.f.out.join("last-button.json"),
            serde_json::to_vec(&pos)?,
        )?;
        self.f.write(self.pointer, "m 0.5 0.5\n")?;
        pause(120);
        self.f.write(self.pointer, "p\n")?;
        pause(120);
        self.f.write(self.pointer, "r\n")
    }
    pub(super) fn producer(
        &mut self,
        text: &str,
        marker: Option<&str>,
        delay: u64,
    ) -> Result<PathBuf> {
        let name = format!("producer-{}.log", self.producer_number);
        self.producer_number += 1;
        let mut args = vec![text.to_owned()];
        if marker.is_some() || delay > 0 {
            args.push(marker.unwrap_or("-").to_owned());
            args.push(delay.to_string());
        }
        self.f.launch(
            &s(&self.opt.producer),
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
            &name,
            false,
        )?;
        let path = self.f.out.join(name);
        wait("clipboard producer", 12, || {
            Ok((fs::read_to_string(&path)?.contains("ready")).then_some(()))
        })?;
        Ok(path)
    }
    pub(super) fn refresh(&self, query: &str) -> Result<()> {
        self.ipc("query", &[query])?;
        pause(180);
        wait("clipboard refresh", 12, || {
            let v = self.state()?;
            Ok((v["busy"] == false && v["refreshPending"] == false).then_some(()))
        })
    }
    pub(super) fn stop(&self) -> Result<()> {
        self.f.call(
            &s(&self.ctl),
            &["--user", "stop", "lumen-clipboard-history.service"],
        )?;
        pause(200);
        Ok(())
    }
    pub(super) fn start(&self) -> Result<()> {
        self.f.call(
            &s(&self.ctl),
            &["--user", "start", "lumen-clipboard-history.service"],
        )?;
        Ok(())
    }
    pub(super) fn paste(&self) -> Result<String> {
        self.f.call("wl-paste", &["--no-newline"])
    }
}
