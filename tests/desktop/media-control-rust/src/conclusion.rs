use super::*;

impl Driver {
    pub(super) fn remove(&mut self, session: &BusConnection) -> Result<()> {
        control_remove(session, "beta")?;
        self.wait_for("one remaining player", || {
            Ok(self.state()?["players"]
                .as_array()
                .is_some_and(|v| v.len() == 1))
        })?;
        control_remove(session, "alpha")?;
        self.wait_for("no active player", || {
            Ok(self.state()?["title"] == "Not Playing")
        })?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn unsupported(&mut self, session: &BusConnection) -> Result<()> {
        control_add(
            session,
            "unsupported",
            json!({"Volume":null,"CanSeek":false}),
        )?;
        self.wait_for("unsupported player", || {
            Ok(self.state()?["players"]
                .as_array()
                .is_some_and(|v| v.len() == 1))
        })?;
        let state = self.state()?;
        require(
            state["volumeSupported"] == false
                && state["volumeEnabled"] == false
                && state["seek"] == false,
            format!("Unsupported capabilities: {state}"),
        )?;
        self.call(
            "grim",
            &[self
                .out
                .join("unsupported.png")
                .to_str()
                .ok_or("Non-UTF8 capture")?],
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn empty(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<()> {
        control_remove(session, "unsupported")?;
        self.wait_for("all players gone", || {
            Ok(self.state()?["players"]
                .as_array()
                .is_some_and(Vec::is_empty))
        })?;
        self.call(
            "grim",
            &[self
                .out
                .join("unavailable.png")
                .to_str()
                .ok_or("Non-UTF8 capture")?],
        )?;
        checks.push(
            "Missing optional volume/seek capabilities and disappearing services remain honest and unavailable");
        Ok(())
    }
}

impl Driver {
    pub(super) fn report(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<()> {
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
        save_json(
            &self.out.join("result.json"),
            &json!({
                "passed":true,"checks":checks,"calls":control_calls(session)?,
                "scope":"Private real D-Bus MPRIS services, native compositor and actual pointer/keyboard"
            }),
        )?;
        println!("PASS native media transport and captured player identity");
        Ok(())
    }
}
