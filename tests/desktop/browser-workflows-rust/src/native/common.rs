use super::*;

impl Native {
    pub(super) fn common(&mut self) -> Result<()> {
        let outputs = self.swaymsg(&["-r", "-t", "get_outputs"])?;
        ensure(
            outputs
                .as_array()
                .is_some_and(|rows| rows.len() == 1 && rows[0]["scale"].as_f64() == Some(1.0)),
            "Unexpected compositor output",
        )?;
        save(&self.out.join("outputs.json"), &outputs)?;
        self.wait_capture("document.querySelector('#sample')", "main.png", None, None)?;
        self.check_sandbox()?;
        self.refocus_page()?;
        self.cancel_save_dialog()
    }
    pub(super) fn check_sandbox(&mut self) -> Result<()> {
        self.navigate("brave://sandbox")?;
        let sandbox = wait(
            "complete actual browser sandbox status",
            Duration::from_secs(15),
            || {
                let href = self.evaluate("location.href")?;
                let body = self.evaluate("document.body.innerText")?;
                let text = body.as_str().unwrap_or("");
                let valid = href.as_str().is_some_and(|v| v.contains("sandbox"))
                    && text.contains("Seccomp-BPF sandbox")
                    && ["PID namespaces", "Namespace sandbox", "User namespaces"]
                        .iter()
                        .any(|v| text.contains(v));
                Ok(valid.then_some(text.to_string()))
            },
        )?;
        fs::write(self.out.join("sandbox-status.txt"), &sandbox)?;
        self.capture("sandbox.png")?;
        let reported_yes = |name: &str| {
            sandbox
                .lines()
                .any(|line| line.contains(name) && line.contains("Yes"))
        };
        ensure(
            reported_yes("Seccomp-BPF sandbox"),
            "Seccomp sandbox absent",
        )?;
        ensure(
            ["Namespace sandbox", "PID namespaces", "User namespaces"]
                .iter()
                .any(|name| reported_yes(name)),
            "Namespace sandbox absent",
        )?;
        self.checks.push(
            "Actual browser status reports namespace and seccomp sandbox enabled without disabling sandbox flags"
                .into());
        Ok(())
    }
    pub(super) fn refocus_page(&mut self) -> Result<()> {
        let origin = self.server.as_ref().ok_or("server")?.origin().to_string();
        self.navigate(&format!("{origin}/page"))?;
        self.wait_eval(
            "document.title",
            json!("Fixture browser workflow"),
            "return to synthetic page",
        )?;
        self.click_page("#sample")?;
        ensure(
            self.evaluate("document.hasFocus()")? == true,
            "Page focus missing",
        )?;
        Ok(())
    }
    pub(super) fn cancel_save_dialog(&mut self) -> Result<()> {
        let existing = self
            .windows()?
            .into_iter()
            .map(|node| node["id"].clone())
            .collect::<HashSet<_>>();
        self.key(&["-M", "ctrl", "-k", "s", "-m", "ctrl"])?;
        let chooser = self.wait_window(
            |node| !existing.contains(&node["id"]),
            "actual retained browser Save As chooser",
        )?;
        save(&self.out.join("save-chooser-tree.json"), &self.tree()?)?;
        self.capture("save-chooser.png")?;
        ensure(
            chooser["lumen_relationships"]["parent"] == self.main["id"],
            "Save chooser parent wrong",
        )?;
        ensure(
            chooser["id"] != self.main["id"],
            "Save chooser reused main window",
        )?;
        self.key(&["-k", "Escape"])?;
        wait("Save As cancellation", Duration::from_secs(15), || {
            Ok(self
                .windows()?
                .iter()
                .all(|node| node["id"] != chooser["id"])
                .then_some(()))
        })?;
        ensure(
            fs::read_dir(&self.downloads)?.next().is_none(),
            "Save cancellation wrote a file",
        )?;
        wait(
            "page focus after Save cancellation",
            Duration::from_secs(15),
            || Ok((self.evaluate("document.hasFocus()")? == true).then_some(())),
        )?;
        self.checks.push(
            "Actual browser Save As uses a separate captured chooser; Escape commits no file and returns page focus"
                .into());
        Ok(())
    }
}
