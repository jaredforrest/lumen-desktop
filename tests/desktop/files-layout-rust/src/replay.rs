use super::*;

impl SelectionFixture {
    pub(super) fn held_reply(
        &self,
        children: &mut Children,
        pointer: usize,
    ) -> Result<(Value, Value)> {
        self.ipc("mode", &["columns"])?;
        wait("all actual column replies before controlled replay", || {
            Ok(self
                .band_state()
                .ok()
                .filter(|v| v["columnsReady"] == true && !v["band"].is_null()))
        })?;
        fs::write(
            self.0.out.join("column-held-ancestor-fact.json"),
            self.ipc("holdAncestorReply", &[])?,
        )?;
        let geometry = self.box_geometry()?;
        self.begin(&geometry, children, pointer)?;
        let before = self.band_state()?;
        let receipt: Value = serde_json::from_str(&self.ipc("replayColumnReply", &["ancestor"])?)?;
        require(
            receipt.get("error").is_none(),
            "Actual ancestor replay precondition missing",
        )?;
        // A separate IPC roundtrip observes QML's queued model/layout work.
        let after = self.band_state()?;
        fs::write(
            self.0.out.join("column-ancestor-reply-held.json"),
            serde_json::to_vec_pretty(
                &json!({"before":before,"receipt":receipt,"after":after,
                        "trace":serde_json::from_str::<Value>(&self.ipc("trace", &[])?)?}),
            )?,
        )?;
        Ok((before, after))
    }
}

impl SelectionFixture {
    pub(super) fn verify_reply(&self, before: &Value, after: &Value) -> Result<()> {
        require(
            before["pending"] == true
                && before["active"] == true
                && before["focus"] == true
                && after["band"] == before["band"]
                && after["view"] == before["view"]
                && after["contentX"] == before["contentX"]
                && after["contentY"] == before["contentY"]
                && after["pending"] == true
                && after["active"] == true
                && after["focus"] == true
                && after["preview"] == before["preview"]
                && after["selection"] == before["selection"],
            "Unrelated actual ancestor reply replaced or canceled the held current-column selection",
        )?;
        Ok(())
    }
}

impl SelectionFixture {
    pub(super) fn commit(
        &self,
        children: &mut Children,
        pointer: usize,
        checks: &mut Vec<String>,
        before: &Value,
    ) -> Result<()> {
        let mut expected = before["preview"]
            .as_array()
            .ok_or("Captured column preview missing")?
            .clone();
        require(
            !expected.is_empty(),
            "Captured column preview must be nonempty",
        )?;
        expected.sort_by_key(|value| value.to_string());
        self.button(children, pointer, "r")?;
        let committed = self.wait("column replay exact physical commit", |v| {
            let Some(paths) = v["selection"].as_array() else {
                return false;
            };
            let mut actual = paths.clone();
            actual.sort_by_key(|value| value.to_string());
            v["pending"] == false && v["preview"].is_null() && actual == expected
        })?;
        fs::write(
            self.0.out.join("column-ancestor-exact-commit.json"),
            serde_json::to_vec_pretty(
                &json!({"expectedMembership":expected,"committed":committed}),
            )?,
        )?;
        self.record(checks, "columns: replayed actual ancestor facts preserve held native band identity, scroll, focus \
            and preview until exact physical commit".into())?;
        Ok(())
    }
}

impl SelectionFixture {
    pub(super) fn cancel(&self, children: &mut Children, pointer: usize, kind: &str) -> Result<()> {
        let geometry = self.box_geometry()?;
        let selection = self.state()?["selection"].clone();
        self.begin(&geometry, children, pointer)?;
        let receipt: Value = serde_json::from_str(&self.ipc("replayColumnReply", &[kind])?)?;
        self.wait("changed own column retires captured selection", |v| {
            v["pending"] == false && v["preview"].is_null()
        })?;
        self.button(children, pointer, "r")?;
        let after = self.state()?;
        fs::write(
            self.0.out.join(format!("column-{kind}-reply-cancel.json")),
            serde_json::to_vec_pretty(
                &json!({"receipt":receipt,"after":after,"selectionBefore":selection}),
            )?,
        )?;
        require(
            after["selection"] == selection,
            "Changed own column committed or retargeted selection",
        )?;
        self.ipc("reloadColumns", &[])?;
        wait("actual column listings restored", || {
            Ok(self
                .band_state()
                .ok()
                .filter(|v| v["columnsReady"] == true && !v["band"].is_null()))
        })?;
        Ok(())
    }
}

impl SelectionFixture {
    pub(super) fn column_reply_journey(
        &self,
        children: &mut Children,
        pointer: usize,
        checks: &mut Vec<String>,
    ) -> Result<()> {
        let (before, after) = self.held_reply(children, pointer)?;
        self.verify_reply(&before, &after)?;
        self.commit(children, pointer, checks, &before)?;
        for kind in ["current", "path", "count"] {
            self.cancel(children, pointer, kind)?;
        }
        self.record(checks,
            "columns: actual current-row, path and column-count changes still cancel held selection without committing"
                .into())
    }
}
