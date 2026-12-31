use super::*;
impl Fixture {
    pub(super) fn duplicate(
        &mut self,
        title: &str,
        identity: i64,
        proof: &mut Value,
    ) -> Result<i64> {
        let (duplicate_id, before_ambiguous) = self.map_duplicate(&title, identity)?;
        let after_ambiguous =
            self.pinned(&title, identity, duplicate_id, before_ambiguous, proof)?;
        self.unbound(&title, after_ambiguous, proof)?;
        self.shell("hideAuxiliary", &[])?;
        wait("hide duplicate", || {
            Ok((self.matching(title)?.len() == 1).then_some(()))
        })?;
        Ok(duplicate_id)
    }
    fn map_duplicate(&mut self, title: &str, identity: i64) -> Result<(i64, Positions)> {
        self.ipc("focus output HEADLESS-1")?;
        self.shell("auxiliary", &[title, "0"])?;
        wait("ambiguous duplicate window", || {
            let rows = self.matching(title)?;
            let state = self.state()?;
            Ok((rows.len() == 2
                && rows.iter().filter(|row| row["id"] != identity).all(|row| {
                    row["window_rect"]["width"] == state["auxiliary"]["width"]
                        && row["window_rect"]["height"] == state["auxiliary"]["height"]
                }))
            .then_some(()))
        })?;
        let matching = self.matching(title)?;
        let duplicate_id = integer(
            &matching
                .iter()
                .find(|row| row["id"] != identity)
                .ok_or("Duplicate ID missing")?["id"],
        )?;
        let before_ambiguous = matching
            .iter()
            .map(|row| (integer(&row["id"]).unwrap_or_default(), row["rect"].clone()))
            .collect::<BTreeMap<_, _>>();
        Ok((duplicate_id, before_ambiguous))
    }
    fn pinned(
        &mut self,
        title: &str,
        identity: i64,
        duplicate_id: i64,
        before_ambiguous: Positions,
        proof: &mut Value,
    ) -> Result<Positions> {
        let completed = integer(&self.state()?["fit"]["completed"])?;
        self.shell("fitRepeated", &[])?;
        wait("ambiguous fit rejection", || {
            let state = self.state()?;
            Ok(
                (integer(&state["fit"]["completed"])? > completed && state["fit"]["busy"] == false)
                    .then_some(()),
            )
        })?;
        let after_ambiguous = self
            .matching(title)?
            .iter()
            .map(|row| (integer(&row["id"]).unwrap_or_default(), row["rect"].clone()))
            .collect::<BTreeMap<_, _>>();
        let ambiguous_state = self.state()?;
        fs::write(
            self.options.output.join("ambiguous-fit-decision.json"),
            serde_json::to_vec_pretty(
                &json!({"state":ambiguous_state,"before":before_ambiguous,"after":after_ambiguous,"original":identity,
                        "duplicate":duplicate_id}),
            )?,
        )?;
        require(
            ambiguous_state["fit"]["error"] == ""
                && ambiguous_state["fit"]["result"]["container"] == identity
                && after_ambiguous == before_ambiguous,
            "Pinned geometry observer lost its exact window when a duplicate mapped",
        )?;
        proof["capturedDuplicateFit"] = ambiguous_state["fit"].clone();
        Ok(after_ambiguous)
    }
    fn unbound(
        &mut self,
        title: &str,
        after_ambiguous: Positions,
        proof: &mut Value,
    ) -> Result<()> {
        let completed = integer(&self.state()?["auxiliary"]["completed"])?;
        self.shell("fitAuxiliary", &[])?;
        wait("unbound ambiguous fit rejection", || {
            let state = self.state()?;
            Ok((integer(&state["auxiliary"]["completed"])? > completed
                && state["auxiliary"]["busy"] == false)
                .then_some(()))
        })?;
        let lookup_state = self.state()?["auxiliary"].clone();
        let after_lookup = self
            .matching(title)?
            .iter()
            .map(|row| (integer(&row["id"]).unwrap_or_default(), row["rect"].clone()))
            .collect::<BTreeMap<_, _>>();
        fs::write(
            self.options
                .output
                .join("unbound-ambiguous-fit-decision.json"),
            serde_json::to_vec_pretty(
                &json!({"state":lookup_state,"before":after_ambiguous,"after":after_lookup}),
            )?,
        )?;
        require(
            lookup_state["error"]
                .as_str()
                .is_some_and(|error| error.contains("ambiguous"))
                && after_lookup == after_ambiguous,
            "Unbound duplicate lookup did not reject ambiguity without changing either window",
        )?;
        proof["ambiguousLookup"] = lookup_state;
        Ok(())
    }
}
