use super::*;

impl Driver {
    pub(super) fn held_day(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        self.ipc("clock", &["2026-04-30"])?;
        self.ipc("today", &[])?;
        self.wait_for("April calendar", || Ok(self.state()?["ready"] == true))?;
        self.ipc("pause", &["true"])?;
        let position = self.point("calendar-day-2026-04-10", 0.5, 0.5)?;
        self.move_to(position.0, position.1)?;
        self.command("p")?;
        self.ipc("clock", &["2026-05-01"])?;
        self.command("r")?;
        self.wait_for("held day identity", || {
            let state = self.state()?;
            Ok(state["selected"] == "2026-04-10" && state["ready"] == true)
        })?;
        checks.push("Month rollover during a held day press preserves the pressed date identity instead of activating \
            the replacement month cell");
        Ok(())
    }
}

impl Driver {
    pub(super) fn held_link(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        self.ipc("clock", &["2026-04-10"])?;
        self.ipc("today", &[])?;
        self.wait_for("April related link", || Ok(self.state()?["ready"] == true))?;
        let position = self.point("calendar-open-related", 0.5, 0.5)?;
        self.move_to(position.0, position.1)?;
        self.command("p")?;
        let count = self.state()?["actions"]
            .as_array()
            .ok_or("Actions missing")?
            .len();
        self.ipc("clock", &["2026-04-11"])?;
        self.command("r")?;
        let state = self.state()?;
        require(
            state["actions"]
                .as_array()
                .is_some_and(|v| v.len() == count + 1)
                && state["actions"][count]["day"] == "2026-04-10"
                && state["selected"] == "2026-04-11",
            format!("Related link press date changed: {state}"),
        )?;
        checks.push("Related-app press captures its date across a clock tick rather than opening a different \
            release-time date");
        Ok(())
    }
}

impl Driver {
    pub(super) fn provider_failure(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        self.ipc("pause", &["false"])?;
        self.wait_for("resumed calendar", || Ok(self.state()?["ready"] == true))?;
        File::create(self.out.join("unavailable"))?;
        self.ipc("refresh", &[])?;
        self.wait_for("provider error", || {
            let state = self.state()?;
            Ok(state["ready"] == true
                && state["error"]
                    .as_str()
                    .is_some_and(|v| v.contains("unavailable")))
        })?;
        require(
            self.state()?["selected"] == "2026-04-11",
            "Provider failure changed selection",
        )?;
        fs::remove_file(self.out.join("unavailable"))?;
        checks.push("Provider failure is explicit and cannot silently select a different date or invoke an app");
        Ok(())
    }
}

impl Driver {
    pub(super) fn report(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        let log = fs::read_to_string(self.out.join("shell.log"))?;
        for marker in [
            "WARN scene:",
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
        ] {
            require(!log.contains(marker), format!("QML error {marker}: {log}"))?;
        }
        let requests: Vec<Value> = fs::read_to_string(self.out.join("requests.jsonl"))?
            .lines()
            .map(serde_json::from_str)
            .collect::<std::result::Result<_, _>>()?;
        require(
            requests
                .iter()
                .all(|row| row["action"] == "list" || row["action"] == "load"),
            format!("Mutating calendar request: {requests:?}"),
        )?;
        save_json(
            &self.out.join("result.json"),
            &json!({
                "passed":true,"checks":checks,"final":self.state()?,
                "requests":requests,
                "scope":"Private compositor, actual desktop calendar widget and pointer/keyboard; synthetic local ICS \
                    mirror only"
            }),
        )?;
        println!(
            "PASS native calendar widget mixed data, rollover and exact single-action identity"
        );
        Ok(())
    }
}
