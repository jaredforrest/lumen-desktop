use super::*;

impl Native {
    pub(super) fn choose_path_keyboard(&mut self, path: &Path, chooser: &Value) -> Result<()> {
        ensure(
            self.portal_facts.is_some(),
            "Keyboard save requires captured standard portal providers",
        )?;
        ensure(
            path.parent() == Some(self.downloads.as_path()),
            "Unexpected keyboard save target",
        )?;
        ensure(
            self.windows()?
                .iter()
                .any(|row| row["id"] == chooser["id"] && row["focused"] == true),
            "Captured chooser lost keyboard focus",
        )?;
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&[&path.file_name().ok_or("Target name")?.to_string_lossy()])?;
        self.key(&["-k", "Tab"])?;
        let mapped = self
            .chooser_mapped
            .get(&as_i64(chooser, "id")?)
            .copied()
            .ok_or("Chooser mapping time")?;
        wait(
            "keyboard chooser minimum display duration",
            Duration::from_secs(3),
            || Ok((mapped.elapsed() >= Duration::from_millis(500)).then_some(())),
        )?;
        self.capture(&format!(
            "keyboard-save-{}-before-accept.png",
            chooser["id"]
        ))?;
        self.traverse_save(chooser)
    }
    pub(super) fn traverse_save(&mut self, chooser: &Value) -> Result<()> {
        // Observe focus through read-only accessibility, then traverse using
        // actual Tab events. Never call accessible focus/action methods.
        let backend = self.portal_facts.as_ref().ok_or("Portal facts")?["backendPid"].clone();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut captured = None;
        for step in 0..20 {
            ensure(
                Instant::now() < deadline,
                "Keyboard Save traversal exceeded observation budget",
            )?;
            let target = self.focus_snapshot(chooser, step, &backend)?;
            if let Some(reference) = &captured {
                ensure(
                    reference == &target["reference"],
                    "Keyboard traversal retargeted Save identity",
                )?;
            } else {
                captured = Some(target["reference"].clone());
            }
            if target["states"]["focused"] == true {
                self.capture(&format!(
                    "keyboard-save-{}-focused-accept.png",
                    chooser["id"]
                ))?;
                return self.key(&["-k", "space"]);
            }
            self.key(&["-k", "Tab"])?;
            thread::sleep(Duration::from_millis(30));
        }
        Err(fail(
            "Save button not reached by bounded keyboard traversal",
        ))
    }
    pub(super) fn focus_snapshot(
        &mut self,
        chooser: &Value,
        step: usize,
        backend: &Value,
    ) -> Result<Value> {
        ensure(
            self.windows()?
                .iter()
                .any(|row| row["id"] == chooser["id"] && row["focused"] == true),
            "Keyboard traversal lost captured chooser",
        )?;
        let rows = self
            .a11y
            .as_mut()
            .ok_or("Private accessibility observer")?
            .snapshot()?;
        save(
            &self
                .out
                .join(format!("keyboard-save-{}-focus-{step}.json", chooser["id"])),
            &json!(rows),
        )?;
        let targets = rows
            .iter()
            .filter(|row| {
                row["pid"] == *backend
                    && row["name"] == "Save"
                    && matches!(row["role"].as_str(), Some("button" | "push button"))
                    && row["states"]["showing"] == true
                    && row["states"]["sensitive"] == true
            })
            .collect::<Vec<_>>();
        ensure(
            targets.len() == 1,
            "Expected one captured standard-provider Save button",
        )?;
        Ok(targets[0].clone())
    }
    pub(super) fn keyboard_save(&mut self) -> Result<()> {
        self.keyboard_route_active = true;
        let chooser = self.open_save()?;
        self.key(&["-k", "Escape"])?;
        wait(
            "keyboard-only initial save cancellation",
            Duration::from_secs(15),
            || {
                Ok(self
                    .windows()?
                    .iter()
                    .all(|row| row["id"] != chooser["id"])
                    .then_some(()))
            },
        )?;
        ensure(
            fs::read_dir(&self.downloads)?.next().is_none(),
            "Keyboard Cancel wrote a file",
        )?;
        wait(
            "keyboard-only Cancel returns page focus",
            Duration::from_secs(15),
            || Ok((self.evaluate("document.hasFocus()")? == true).then_some(())),
        )?;
        self.checks
            .push("Keyboard-only Save As and Escape Cancel preserve files and page focus".into());
        self.new_save()?;
        let origin = self.server.as_ref().ok_or("Server")?.origin().to_string();
        self.navigate(&format!("{origin}/page"))?;
        self.wait_eval(
            "document.title",
            json!("Fixture browser workflow"),
            "synthetic page before keyboard overwrite",
        )?;
        self.checks.push("Keyboard-only new target save uses captured chooser and exact complete provider/file identity"
                .into());
        self.overwrite()
    }
}
