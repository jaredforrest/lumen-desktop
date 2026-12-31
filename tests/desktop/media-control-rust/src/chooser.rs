use super::*;

impl Driver {
    pub(super) fn cold(&mut self, control: &Proxy<'_>) -> Result<Value> {
        control.call::<_, _, ()>("Add", &(json!({"name":"gamma","identity":"Player gamma","holdIdentity":true,
                    "properties":{}}).to_string(),))?;
        self.wait_for("three media players", || {
            Ok(self.state()?["players"]
                .as_array()
                .is_some_and(|v| v.len() == 3))
        })?;
        let cold = self.state()?;
        save_json(&self.out.join("chooser-held-identity.json"), &cold)?;
        require(
            cold["players"].as_array().is_some_and(|rows| {
                rows.iter().any(|row| {
                    row["name"] == "org.mpris.MediaPlayer2.gamma" && row["identity"] == ""
                })
            }),
            "Controlled player Identity was not held independently of Player publication",
        )?;
        Ok(cold)
    }
}

impl Driver {
    pub(super) fn hydrate(&mut self, control: &Proxy<'_>, cold: &Value) -> Result<()> {
        control.call::<_, _, ()>("ReleaseIdentity", &("gamma",))?;
        self.wait_for("closed chooser observes hydrated player Identity", || {
            let state = self.state()?;
            save_json(&self.out.join("chooser-identity-released.json"), &state)?;
            Ok(state["sourceOpen"] == false
                && state["players"].as_array().is_some_and(|rows| {
                    rows.iter().any(|row| {
                        row["name"] == "org.mpris.MediaPlayer2.gamma"
                            && row["identity"] == "Player gamma"
                    })
                })
                && state["choices"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|row| row == "Player gamma")))
        })?;
        require(
            cold["choices"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row == "Media player")),
            format!("Cold media source lacks nonempty stable fallback: {cold}"),
        )?;
        save_json(&self.out.join("chooser-before-open.json"), &self.state()?)?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn open(&mut self) -> Result<Value> {
        self.ipc("focus", &["media-source"])?;
        self.key(&["-k", "space"])?;
        self.wait_for("source chooser open", || {
            Ok(self.state()?["sourceOpen"] == true)
        })?;
        let open_snapshot = self.state()?;
        save_json(
            &self.out.join("chooser-open-before-removal.json"),
            &open_snapshot,
        )?;
        let frozen_choices = open_snapshot["choices"].clone();
        Ok(frozen_choices)
    }
}

impl Driver {
    pub(super) fn replace(
        &mut self,
        session: &BusConnection,
        control: &Proxy<'_>,
        frozen_choices: &Value,
    ) -> Result<()> {
        control_remove(session, "gamma")?;
        control.call::<_, _, ()>(
            "Add",
            &(json!({"name":"delta","identity":" \t ","properties":{}}).to_string(),),
        )?;
        self.wait_for("replacement source list", || {
            let state = self.state()?;
            Ok(state["players"].as_array().is_some_and(|rows| {
                rows.len() == 3
                    && rows
                        .iter()
                        .any(|row| row["name"] == "org.mpris.MediaPlayer2.delta")
                    && !rows
                        .iter()
                        .any(|row| row["name"] == "org.mpris.MediaPlayer2.gamma")
            }))
        })?;
        save_json(
            &self.out.join("chooser-after-replacement.json"),
            &self.state()?,
        )?;
        let choices = self.state()?["choices"]
            .as_array()
            .ok_or("Source choices missing")?
            .clone();
        require(
            Value::Array(choices.clone()) == *frozen_choices
                && choices.iter().any(|row| row == "Player gamma"),
            format!("Open chooser identity changed: {choices:?}"),
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn close(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<()> {
        self.key(&["-k", "End", "-k", "Return"])?;
        self.wait_for("source chooser closed", || {
            Ok(self.state()?["sourceOpen"] == false)
        })?;
        require(
            self.selected()?.ends_with(".beta"),
            format!("Stale chooser selected {}", self.selected()?),
        )?;
        self.wait_for("closed chooser whitespace Identity fallback", || {
            let state = self.state()?;
            save_json(&self.out.join("chooser-whitespace-identity.json"), &state)?;
            Ok(state["players"].as_array().is_some_and(|rows| {
                rows.iter().any(|row| {
                    row["name"] == "org.mpris.MediaPlayer2.delta" && row["identity"] == " \t "
                })
            }) && state["choices"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row == "Media player")))
        })?;
        control_remove(session, "delta")?;
        self.wait_for("two players after chooser", || {
            Ok(self.state()?["players"]
                .as_array()
                .is_some_and(|v| v.len() == 2))
        })?;
        checks.push("An open source chooser retains its labels and identities; a removed choice cannot select a \
            replacement row");
        Ok(())
    }
}
