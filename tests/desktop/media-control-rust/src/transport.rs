use super::*;

impl Driver {
    pub(super) fn held(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<usize> {
        let before = control_calls(session)?.len();
        let point = self.point("media-next", 0.5)?;
        self.move_to(point.0, point.1)?;
        self.command("p")?;
        self.ipc("select", &["org.mpris.MediaPlayer2.alpha"])?;
        self.command("r")?;
        require(
            control_calls(session)?.len() == before,
            format!(
                "Held pointer action retargeted: {:?}",
                control_calls(session)?
            ),
        )?;
        checks.push(
            "Pointer press/release cannot redirect a pending action to a newly selected player",
        );
        Ok(before)
    }
}

impl Driver {
    pub(super) fn replacement(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
        before: usize,
    ) -> Result<()> {
        self.ipc("select", &["org.mpris.MediaPlayer2.beta"])?;
        self.wait_for("beta reselected", || {
            Ok(self.selected()?.ends_with(".beta"))
        })?;
        let point = self.point("media-next", 0.5)?;
        self.move_to(point.0, point.1)?;
        self.command("p")?;
        control_remove(session, "beta")?;
        self.wait_for("one player after beta removal", || {
            Ok(self.state()?["players"]
                .as_array()
                .is_some_and(|v| v.len() == 1))
        })?;
        control_add(
            session,
            "beta",
            json!({
                "Metadata":{"mpris:trackid":"/fixture/new","mpris:length":100000000,
                    "xesam:title":"Replacement title"}
            }),
        )?;
        self.wait_for("replacement beta title", || {
            Ok(self.state()?["title"] == "Replacement title")
        })?;
        self.command("r")?;
        require(
            control_calls(session)?.len() == before,
            format!(
                "Held pointer action reached replacement: {:?}",
                control_calls(session)?
            ),
        )?;
        checks.push("Replacement owner with the same service name receives no action held on its predecessor");
        Ok(())
    }
}

impl Driver {
    pub(super) fn keyboard_next(&mut self, session: &BusConnection) -> Result<Vec<Value>> {
        let before = control_calls(session)?.len();
        self.ipc("focus", &["media-next"])?;
        self.key(&["-k", "space"])?;
        self.wait_for("keyboard Next", || {
            Ok(control_calls(session)?.len() == before + 1)
        })?;
        let calls = control_calls(session)?;
        require(
            calls
                .last()
                .is_some_and(|row| row["method"] == "Next" && row["generation"] == 5),
            format!("Keyboard Next owner: {calls:?}"),
        )?;
        Ok(calls)
    }
}

impl Driver {
    pub(super) fn accessible_next(
        &mut self,
        session: &BusConnection,
        a11y: &BusConnection,
        calls: &[Value],
    ) -> Result<()> {
        let before = calls.len();
        let target = wait("AT-SPI Next track", || {
            accessible(
                a11y,
                "Next track",
                &self.out.join("accessibility-tree.json"),
            )
        })?;
        let action = Proxy::new(
            a11y,
            target.0.as_str(),
            target.1.as_str(),
            "org.a11y.atspi.Action",
        )?;
        let done: bool = action.call("DoAction", &(0i32,))?;
        require(done, "AT-SPI Next action declined")?;
        self.wait_for("AT-SPI Next call", || {
            Ok(control_calls(session)?.len() == before + 1)
        })?;
        let calls = control_calls(session)?;
        require(
            calls
                .last()
                .is_some_and(|row| row["method"] == "Next" && row["generation"] == 5),
            format!("AT-SPI Next owner: {calls:?}"),
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn labels(
        &mut self,
        a11y: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<()> {
        for label in ["Media source", "Player volume", "Now Playing"] {
            require(
                accessible(a11y, label, &self.out.join("accessibility-tree.json"))?.is_some(),
                format!("AT-SPI label missing: {label}"),
            )?;
        }
        checks.push("Actual private AT-SPI exposes media context/source/volume and dispatches the enabled Next action \
            to its exact owner");
        Ok(())
    }
}
