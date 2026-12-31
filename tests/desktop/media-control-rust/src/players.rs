use super::*;

impl Driver {
    pub(super) fn first_player(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<()> {
        require(
            self.state()?["playEnabled"] == false,
            "No-service playback was enabled",
        )?;
        checks.push("No service leaves playback unavailable");
        control_add(session, "alpha", json!({"PlaybackStatus":"Playing"}))?;
        self.wait_for("alpha playback", || {
            let state = self.state()?;
            Ok(state["playing"] == true && state["title"] == "Synthetic title")
        })?;
        let state = self.state()?;
        require(
            state["artist"] == "Synthetic artist"
                && state["volumeSupported"] == true
                && state["seek"] == true,
            format!("Alpha metadata or capabilities: {state}"),
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn second_player(&mut self, session: &BusConnection) -> Result<()> {
        control_add(
            session,
            "beta",
            json!({
                "PlaybackStatus":"Paused",
                "Metadata":{"mpris:trackid":"/fixture/beta","mpris:length":240000000,
                    "xesam:title":"Second title","xesam:artist":["Second artist"]}
            }),
        )?;
        self.wait_for("two media players", || {
            Ok(self.state()?["players"]
                .as_array()
                .is_some_and(|v| v.len() == 2))
        })?;
        self.ipc("focus", &["media-source"])?;
        self.key(&["-k", "End"])?;
        self.wait_for("beta selected", || Ok(self.selected()?.ends_with(".beta")))?;
        require(
            self.state()?["title"] == "Second title",
            "Beta title unavailable",
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn keyboard_play(&mut self, session: &BusConnection) -> Result<()> {
        let before = control_calls(session)?.len();
        self.ipc("focus", &["media-play"])?;
        self.key(&["-k", "space"])?;
        self.wait_for("beta keyboard play", || {
            Ok(control_calls(session)?.len() == before + 1)
        })?;
        let calls = control_calls(session)?;
        require(
            calls.last().is_some_and(|row| {
                row["name"].as_str().is_some_and(|v| v.ends_with(".beta"))
                    && (row["method"] == "Play" || row["method"] == "PlayPause")
            }),
            format!("Keyboard targeted wrong player: {calls:?}"),
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn paint(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        let supported = self.out.join("supported.png");
        self.wait_for("painted supported media", || {
            self.call("grim", &[supported.to_str().ok_or("Non-UTF8 screenshot")?])?;
            let bottom = (30. + number(&self.state()?, "height")?).round() as usize;
            let (_, deviation) = screenshot_moments(&supported, [30, 30, 350, bottom])?;
            Ok(deviation.into_iter().fold(0., f64::max) > 10.)
        })?;
        checks.push("Actual MPRIS properties supply title/artist/status and keyboard source selection/play target the \
            second player");
        Ok(())
    }
}
