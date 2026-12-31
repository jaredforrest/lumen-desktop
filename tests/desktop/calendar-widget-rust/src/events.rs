use super::*;

impl Driver {
    pub(super) fn pointer_event(&mut self, before: usize, event_id: &str) -> Result<()> {
        self.click(self.point(&format!("calendar-event-{event_id}"), 0.5, 0.5)?)?;
        let state = self.state()?;
        require(
            state["actions"]
                .as_array()
                .is_some_and(|v| v.len() == before + 1)
                && state["actions"][before]["id"] == event_id
                && state["actions"][before]["day"] == "2026-11-01",
            format!("Pointer event action: {state}"),
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn keyboard_event(
        &mut self,
        checks: &mut Vec<&'static str>,
        before: usize,
        event_id: &str,
    ) -> Result<()> {
        self.ipc("focusGrid", &[])?;
        self.focus_until(&format!("calendar-event-{event_id}"))?;
        self.key(&["-k", "space"])?;
        let state = self.state()?;
        require(
            state["actions"]
                .as_array()
                .is_some_and(|v| v.len() == before + 2)
                && state["actions"][before + 1]["id"] == event_id,
            format!("Keyboard event action: {state}"),
        )?;
        checks.push("Actual event pointer and keyboard activations each open exactly the same provider/calendar/event \
            identity once");
        Ok(())
    }
}

impl Driver {
    pub(super) fn open_event(
        &mut self,
        checks: &mut Vec<&'static str>,
        before: usize,
    ) -> Result<()> {
        self.ipc("clock", &["2026-11-01"])?;
        self.ipc("today", &[])?;
        self.wait_for("today events", || {
            let state = self.state()?;
            Ok(state["ready"] == true && state["events"].as_array().is_some_and(|v| v.len() == 4))
        })?;
        let wanted = self.state()?["events"][1].clone();
        let event_id = wanted["id"].as_str().ok_or("Event ID missing")?;
        let event_name = self.ipc("eventName", &[])?;
        require(
            ["iCloud", "Travel", "Europe/London"]
                .iter()
                .all(|part| event_name.contains(part)),
            format!("Event accessible name: {event_name}"),
        )?;
        self.pointer_event(before, event_id)?;
        self.keyboard_event(checks, before, event_id)?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn focus_related(&mut self) -> Result<()> {
        self.focus_until("calendar-open-related")?;
        pause(200);
        let state = self.state()?;
        let related = &state["related"];
        require(
            number(related, "y")? >= 0.
                && number(related, "y")? + number(related, "height")? < 760.,
            format!("Related app link offscreen: {state}"),
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn keyboard_related(&mut self, before: usize) -> Result<()> {
        self.key(&["-k", "space"])?;
        let state = self.state()?;
        require(
            state["actions"]
                .as_array()
                .is_some_and(|v| v.len() == before + 3)
                && state["actions"][before + 2]["kind"] == "related"
                && state["actions"][before + 2]["day"] == "2026-11-01",
            format!("Keyboard related action: {state}"),
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn pointer_related(
        &mut self,
        checks: &mut Vec<&'static str>,
        before: usize,
    ) -> Result<()> {
        self.click(self.point("calendar-open-related", 0.5, 0.5)?)?;
        let state = self.state()?;
        require(
            state["actions"]
                .as_array()
                .is_some_and(|v| v.len() == before + 4)
                && state["actions"][before + 3]["kind"] == "related"
                && state["actions"][before + 3]["day"] == "2026-11-01",
            format!("Pointer related action: {state}"),
        )?;
        checks.push("Related-app link is distinct, reachable after focus scrolling, and each pointer/keyboard \
            activation opens exactly once");
        Ok(())
    }
}

impl Driver {
    pub(super) fn grid(&mut self, checks: &mut Vec<&'static str>, before: usize) -> Result<()> {
        self.call(
            "grim",
            &[self
                .out
                .join("mixed-widget-dark.png")
                .to_str()
                .ok_or("Non-UTF8 capture")?],
        )?;
        self.ipc("focusGrid", &[])?;
        self.key(&["-k", "Right"])?;
        let state = self.state()?;
        require(
            state["selected"] == "2026-11-02"
                && state["events"].as_array().is_some_and(Vec::is_empty)
                && state["actions"]
                    .as_array()
                    .is_some_and(|v| v.len() == before + 4),
            format!("Arrow navigation: {state}"),
        )?;
        checks.push("Actual calendar-grid arrow navigation changes the date once without invoking the associated app");
        Ok(())
    }
}
