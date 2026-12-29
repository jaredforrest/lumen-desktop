use super::*;
impl Fixture {
    pub(super) fn finish(&mut self) -> Result<()> {
        self.logs()?;
        self.tree_artifact("final-tree.json")?;
        let mut checks = vec![
            "private AT-SPI bus",
            "actual roles and names",
            "protocol focus reflected in state",
            "physical Space activates controls",
            "checked state propagated",
            "widget row role/context/read order and keyboard selection",
            "removed widget restores focus",
            "Overview group Return and AT-SPI dispatch exact fresh intents",
            "Overview dialog returns focus to opener",
            "session dialog role, context, read order and default focus",
            "keyboard session cancellation and one simulated AT-SPI confirmation",
            "notification primary and stack actions work through AT-SPI and keyboard",
            "launcher toolbar toggles expose checkbox state and accept keyboard and assistive actions",
            "disabled application provider blocks grid action",
            "Escape closes launcher from toolbar focus",
            "launcher list/grid result roles and captured-key keyboard and assistive actions",
            "removed/hidden result references cannot launch another app",
            "Dock menu-item actions activate exact native window once",
            "window removal invalidates Dock menu without bystander focus",
            "retired Dock menu actions cannot replay into a fresh menu",
        ];
        if self.o.full_shell {
            checks.extend([
                "actual Settings search named, editable and focusable through AT-SPI",
                "actual Files view selector exposes combo-box role and keyboard traversal",
            ]);
        }
        self.events = self.state_events()?;
        let status: Value = serde_json::from_slice(&fs::read(self.output("bus-status.json"))?)?;
        save(
            &self.output("result.json"),
            &json!({"passed":true,"bus":self.bus_address,"status":status,"events":self.events,"checks":checks}),
        )?;
        println!("{}", self.output("result.json").display());
        Ok(())
    }

    fn logs(&mut self) -> Result<()> {
        for log in ["fixture.log", "desktop.log"] {
            if log == "desktop.log" && !self.o.full_shell {
                continue;
            }
            let data = fs::read_to_string(self.output(log))?;
            for line in data
                .lines()
                .filter(|l| l.contains("qt.accessibility.atspi:"))
            {
                let marker = "Could not find accessible on path: \"";
                ensure(
                    line.starts_with("  WARN qt.accessibility.atspi: ") && line.contains(marker),
                    format!("Unexpected AT-SPI warning: {line}"),
                )?;
                let path = line
                    .split(marker)
                    .nth(1)
                    .and_then(|v| v.strip_suffix('"'))
                    .ok_or("AT-SPI warning path")?;
                ensure(
                    self.expected_stale.contains(path),
                    format!("Unexpected stale path {path}"),
                )?;
            }
            for bad in [
                "Failed to load configuration",
                "ReferenceError:",
                "TypeError:",
            ] {
                ensure(!data.contains(bad), format!("{log}: {bad}"))?;
            }
        }
        Ok(())
    }
}
