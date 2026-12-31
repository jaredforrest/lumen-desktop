use super::*;

impl Driver {
    pub(super) fn hold_play(&mut self, session: &BusConnection) -> Result<usize> {
        control_configure(session, "beta", json!({"PlaybackStatus":"Paused"}))?;
        self.wait_for("paused beta", || Ok(self.state()?["playing"] == false))?;
        let before = control_calls(session)?.len();
        let point = self.point("media-play", 0.5)?;
        self.move_to(point.0, point.1)?;
        self.command("p")?;
        save_json(&self.out.join("held-play-before.json"), &self.state()?)?;
        Ok(before)
    }
}

impl Driver {
    pub(super) fn play(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
        before: usize,
    ) -> Result<()> {
        control_configure(session, "beta", json!({"PlaybackStatus":"Playing"}))?;
        self.wait_for("concurrent playback", || {
            Ok(self.state()?["playing"] == true)
        })?;
        save_json(&self.out.join("held-play-after.json"), &self.state()?)?;
        self.command("r")?;
        self.wait_for("play intent settled", || {
            Ok(self.state()?["pending"].is_null())
        })?;
        require(
            self.state()?["playing"] == true
                && control_calls(session)?[before..]
                    .iter()
                    .all(|row| row["method"] == "Play"),
            format!("Held play intent changed: {:?}", control_calls(session)?),
        )?;
        checks.push("A held Play intent stays Play when another client starts the same player before release");
        Ok(())
    }
}

impl Driver {
    pub(super) fn disable(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<usize> {
        control_configure(
            session,
            "beta",
            json!({
                "CanGoNext":false,"CanSeek":false,"CanControl":false
            }),
        )?;
        self.wait_for("capabilities disabled", || {
            let state = self.state()?;
            Ok(state["nextEnabled"] == false
                && state["playEnabled"] == false
                && state["seek"] == false
                && state["volumeEnabled"] == false)
        })?;
        let before = control_calls(session)?.len();
        self.click_name("media-next", 0.5)?;
        require(
            control_calls(session)?.len() == before,
            "Disabled Next sent a call",
        )?;
        checks.push(
            "Live capability loss disables transport, position and player-volume controls without sending commands");
        Ok(before)
    }
}

impl Driver {
    pub(super) fn volume(&mut self, session: &BusConnection, before: usize) -> Result<Vec<Value>> {
        control_configure(
            session,
            "beta",
            json!({
                "CanControl":true,"CanSeek":true,"CanGoNext":true
            }),
        )?;
        self.wait_for("capabilities restored", || {
            let state = self.state()?;
            Ok(state["volumeEnabled"] == true && state["seek"] == true)
        })?;
        self.ipc("focus", &["media-volume"])?;
        self.key(&["-k", "Right"])?;
        self.wait_for("volume Set call", || {
            Ok(control_calls(session)?.len() > before)
        })?;
        let calls = control_calls(session)?;
        require(
            calls
                .last()
                .is_some_and(|row| row["method"] == "Set" && row["args"][0] == "Volume")
                && number(&self.state()?, "volume")? > 0.5,
            format!("Volume action: {calls:?}"),
        )?;
        Ok(calls)
    }
}

impl Driver {
    pub(super) fn seek(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
        calls: &[Value],
    ) -> Result<()> {
        let before = calls.len();
        self.click_name("media-position", 0.7)?;
        self.wait_for("SetPosition call", || {
            Ok(control_calls(session)?.len() > before)
        })?;
        require(
            control_calls(session)?
                .last()
                .is_some_and(|row| row["method"] == "SetPosition"),
            "Position did not invoke SetPosition",
        )?;
        checks.push("Real keyboard player-volume and pointer position controls write typed MPRIS properties/methods");
        Ok(())
    }
}
