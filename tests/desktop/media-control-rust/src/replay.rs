use super::*;

impl Driver {
    pub(super) fn freeze(&mut self, control: &Proxy<'_>) -> Result<Value> {
        control.call::<_, _, ()>("Add", &(json!({"name":"epsilon","identity":"Player epsilon","holdIdentity":true,
                    "properties":{}}).to_string(),))?;
        self.wait_for("closed chooser cold Identity fallback", || {
            let state = self.state()?;
            Ok(state["players"].as_array().is_some_and(|rows| {
                rows.iter().any(|row| {
                    row["name"] == "org.mpris.MediaPlayer2.epsilon" && row["identity"] == ""
                })
            }) && state["choices"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row == "Media player")))
        })?;
        self.ipc("focus", &["media-source"])?;
        self.key(&["-k", "space"])?;
        self.wait_for("cold source chooser open", || {
            Ok(self.state()?["sourceOpen"] == true)
        })?;
        let frozen = self.state()?["choices"].clone();
        require(
            frozen
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row == "Media player")),
            "Popup did not capture cold fallback at open",
        )?;
        Ok(frozen)
    }
}

impl Driver {
    pub(super) fn release_identity(&mut self, control: &Proxy<'_>, frozen: &Value) -> Result<()> {
        control.call::<_, _, ()>("ReleaseIdentity", &("epsilon",))?;
        self.wait_for("Identity hydrated while popup remains open", || {
            let state = self.state()?;
            save_json(&self.out.join("chooser-open-hydrated.json"), &state)?;
            Ok(state["sourceOpen"] == true
                && state["players"].as_array().is_some_and(|rows| {
                    rows.iter().any(|row| {
                        row["name"] == "org.mpris.MediaPlayer2.epsilon"
                            && row["identity"] == "Player epsilon"
                    })
                }))
        })?;
        require(
            self.state()?["choices"] == *frozen,
            "Hydration replaced the open chooser snapshot",
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn restore(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<()> {
        self.key(&["-k", "Escape"])?;
        self.wait_for(
            "closed chooser refreshes previously frozen Identity",
            || {
                let state = self.state()?;
                save_json(&self.out.join("chooser-closed-hydrated.json"), &state)?;
                Ok(state["sourceOpen"] == false
                    && state["choices"]
                        .as_array()
                        .is_some_and(|rows| rows.iter().any(|row| row == "Player epsilon")))
            },
        )?;
        control_remove(session, "epsilon")?;
        self.wait_for("two players after hydration", || {
            Ok(self.state()?["players"]
                .as_array()
                .is_some_and(|rows| rows.len() == 2))
        })?;
        checks.push("Independent Identity hydration supplies stable nonempty fallback, refreshes only closed labels, \
            and preserves the open snapshot through real property arrival");
        Ok(())
    }
}

impl Driver {
    pub(super) fn reopen(&mut self) -> Result<()> {
        self.ipc("focus", &["media-source"])?;
        self.key(&["-k", "space"])?;
        self.wait_for("chooser open before same-turn close replay", || {
            Ok(self.state()?["sourceOpen"] == true)
        })?;
        self.ipc("reopenReplacementReplay", &[])?;
        self.wait_for("deferred close callback replay observed", || {
            Ok(self.state()?["deferredReplay"].is_object())
        })?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn verify_replay(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        let replay = self.state()?;
        save_json(
            &self.out.join("chooser-deferred-close-replay.json"),
            &replay,
        )?;
        require(
            replay["deferredReplay"]["closedObserved"] == 1
                && replay["deferredReplay"]["opened"] == true
                && replay["deferredReplay"]["liveSourceCount"] == 2
                && replay["deferredReplay"]["liveLabels"] != replay["deferredReplay"]["before"]
                && replay["deferredReplay"]["before"]
                    .as_array()
                    .is_some_and(|rows| rows.len() == 2)
                && replay["deferredReplay"]["sameObjects"] == true
                && replay["sourceOpen"] == true,
            format!("Deferred old close callback replaced reopened snapshot: {replay}"),
        )?;
        self.key(&["-k", "Escape"])?;
        self.wait_for("live model restored after replay", || {
            Ok(self.state()?["sourceOpen"] == false
                && self.state()?["players"]
                    .as_array()
                    .is_some_and(|rows| rows.len() == 2))
        })?;
        checks.push("Controlled same-turn actual popup close/reopen and observed-model replay cannot let a deferred \
            old close replace the new open object snapshot");
        Ok(())
    }
}
