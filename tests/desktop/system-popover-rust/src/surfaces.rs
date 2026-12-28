use super::*;

impl Driver {
    pub(super) fn focus(&mut self, name: &str) -> Result<Vec<Value>> {
        self.ipc("open", &[name])?;
        pause(600);
        if name == "Controls" {
            self.ipc("longLabels", &[])?;
        }
        let mut snapshots = Vec::new();
        for index in 0..35 {
            self.call("wtype", &["-k", "Tab"])?;
            pause(80);
            let state = self.state()?;
            if !state["focused"].is_null() {
                require(
                    state["focused"]["reachable"] == true,
                    format!("{name} focus {index} clipped: {}", state["focused"]),
                )?;
            }
            snapshots.push(state);
        }
        Ok(snapshots)
    }
}

impl Driver {
    pub(super) fn verify(&mut self, name: &str, snapshots: &[Value]) -> Result<BTreeSet<String>> {
        save_json(
            &self.out.join(format!("{name}-focus.json")),
            &json!(snapshots),
        )?;
        let screenshot = self.out.join(format!("{name}.png"));
        self.call("grim", &[screenshot.to_str().ok_or("Non-UTF8 screenshot")?])?;
        require(
            screenshot_variation(&screenshot)? > 10.,
            format!("Blank {name} popover"),
        )?;
        let commands: BTreeSet<String> = snapshots
            .iter()
            .filter_map(|row| row["focused"]["text"].as_str().map(str::to_owned))
            .collect();
        require(
            commands.len() >= 2,
            format!("{name} has too few focused commands: {commands:?}"),
        )?;
        Ok(commands)
    }
}

impl Driver {
    pub(super) fn controls(
        &mut self,
        name: &str,
        snapshots: &[Value],
        commands: &BTreeSet<String>,
    ) -> Result<()> {
        if name == "Controls" {
            let labels: Vec<&Value> = snapshots
                .iter()
                .flat_map(|snap| snap["texts"].as_array().into_iter().flatten())
                .filter(|text| text["text"] == "Display configuration and arrangement preferences")
                .collect();
            require(
                !labels.is_empty()
                    && labels
                        .iter()
                        .all(|row| row["truncated"] == false && row["size"] == 18),
                format!("Enlarged Controls label clipped: {labels:?}"),
            )?;
            require(
                commands.contains("System Settings…"),
                format!("Settings command missing: {commands:?}"),
            )?;
        }
        Ok(())
    }
}

impl Driver {
    pub(super) fn commands(&mut self, name: &str, commands: &BTreeSet<String>) -> Result<()> {
        if name == "Now Playing" {
            for required in [
                "media-source",
                "media-position",
                "media-volume",
                "media-play",
                "media-next",
                "media-previous",
            ] {
                require(
                    commands.contains(required),
                    format!("Media command {required} missing: {commands:?}"),
                )?;
            }
        }
        if name == "Date" {
            require(
                commands.contains("Edit Widgets") && commands.contains("Open Calendar"),
                format!("Date footer commands missing: {commands:?}"),
            )?;
        }
        if name == "session" {
            require(
                commands.contains("Cancel") && commands.contains("Continue"),
                format!("Session footer commands missing: {commands:?}"),
            )?;
        }
        Ok(())
    }
}
