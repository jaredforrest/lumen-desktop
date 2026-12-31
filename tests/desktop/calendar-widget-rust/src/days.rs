use super::*;

impl Driver {
    pub(super) fn wall_time(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        let wall_time = self.ipc("wallTime", &[])?;
        require(
            wall_time.contains("1:30"),
            format!("Calendar wall time: {wall_time}"),
        )?;
        checks.push("Calendar-zone wall-time label is not normalised through the host DST gap");
        let initial = self.state()?;
        require(
            initial["selected"] == "2026-10-31"
                && initial["events"].as_array().is_some_and(|v| v.len() == 2),
            format!("Initial calendar state: {initial}"),
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn rollover(&mut self) -> Result<()> {
        File::create(self.out.join("delay"))?;
        self.ipc("clock", &["2026-11-01"])?;
        let immediate = self.state()?;
        require(
            immediate["selected"] == "2026-11-01"
                && immediate["month"] == "2026-11-01"
                && immediate["events"].as_array().is_some_and(Vec::is_empty),
            format!("Stale rollover state: {immediate}"),
        )?;
        self.wait_for("mixed calendar events", || {
            let state = self.state()?;
            Ok(state["ready"] == true && state["events"].as_array().is_some_and(|v| v.len() == 4))
        })?;
        fs::remove_file(self.out.join("delay"))?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn mixed(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        let mixed = self.state()?;
        let times: Vec<_> = mixed["events"]
            .as_array()
            .ok_or("Events missing")?
            .iter()
            .map(|event| event["startTime"].as_str().unwrap_or("").to_owned())
            .collect();
        require(
            times == ["00:00", "01:30", "02:00", "03:00"],
            format!("Mixed order: {mixed}"),
        )?;
        require(
            mixed["events"][0]["allDay"] == true && mixed["events"][1]["calendar"] == "Travel",
            format!("Mixed data: {mixed}"),
        )?;
        checks.push("Following-today month rollover clears stale prior-day rows while delayed read-only provider \
            returns mixed all-day, overlapping and cross-timezone data");
        Ok(())
    }
}

impl Driver {
    pub(super) fn body(&mut self) -> Result<usize> {
        let before = self.state()?["actions"]
            .as_array()
            .ok_or("Actions missing")?
            .len();
        let body = self.point("widget-calendar-content", 0.25, 0.4)?;
        self.click(body)?;
        let state = self.state()?;
        require(
            state["actions"]
                .as_array()
                .is_some_and(|v| v.len() == before)
                && state["selected"] == "2026-11-01",
            format!("Background click mutated calendar: {state}"),
        )?;
        Ok(before)
    }
}

impl Driver {
    pub(super) fn select_day(
        &mut self,
        checks: &mut Vec<&'static str>,
        before: usize,
    ) -> Result<()> {
        let day = self.point("calendar-day-2026-11-02", 0.5, 0.5)?;
        self.click(day)?;
        self.wait_for("day selection", || {
            let state = self.state()?;
            Ok(state["selected"] == "2026-11-02" && state["ready"] == true)
        })?;
        let state = self.state()?;
        require(
            state["events"].as_array().is_some_and(Vec::is_empty)
                && state["actions"]
                    .as_array()
                    .is_some_and(|v| v.len() == before),
            format!("Day selection invoked an action: {state}"),
        )?;
        self.ipc("clock", &["2026-12-01"])?;
        let state = self.state()?;
        require(
            state["selected"] == "2026-11-02"
                && state["month"] == "2026-11-01"
                && state["following"] == false,
            format!("Explicit selection lost: {state}"),
        )?;
        checks.push("Actual day pointer activation selects once without opening the app; explicit selection survives \
            later clock/month rollover");
        Ok(())
    }
}
