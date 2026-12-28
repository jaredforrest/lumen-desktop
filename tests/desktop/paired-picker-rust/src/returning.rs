use super::*;
impl Picker<'_> {
    pub(super) fn return_source(&self, cid: i64, rid: i64) -> Result<()> {
        route(self.quickshell, self.fixture, self.values, cid, "manage")?;
        wait("return picker", || {
            loaded(self.quickshell, self.fixture, self.values, cid)
        })?;
        click(
            self.quickshell,
            self.fixture,
            self.values,
            "Return to Desktop",
        )?;
        wait("source return", || {
            Ok(
                (state(self.quickshell, self.fixture, self.values)?["visible"] == false)
                    .then_some(()),
            )
        })?;
        let kept =
            node_by_id(self.swaymsg, self.values, cid)?.ok_or("Source missing after return")?;
        let survivor = node_by_id(self.swaymsg, self.values, rid)?.ok_or("Survivor missing")?;
        require(
            kept["lumen_pair"]["id"].is_null() && survivor["lumen_pair"]["survivor"] == true,
            "Return did not preserve survivor",
        )?;
        Ok(())
    }
    pub(super) fn return_survivor(&self, rid: i64) -> Result<()> {
        route(self.quickshell, self.fixture, self.values, rid, "manage")?;
        wait("survivor picker", || {
            loaded(self.quickshell, self.fixture, self.values, rid)
        })?;
        click(
            self.quickshell,
            self.fixture,
            self.values,
            "Return to Desktop",
        )?;
        wait("survivor return", || {
            Ok(
                (state(self.quickshell, self.fixture, self.values)?["visible"] == false)
                    .then_some(()),
            )
        })?;
        let restored =
            node_by_id(self.swaymsg, self.values, rid)?.ok_or("Restored partner missing")?;
        require(
            restored["fullscreen_mode"] == 0 && restored["lumen_pair"]["survivor"] == false,
            "Survivor did not return to desktop",
        )?;
        Ok(())
    }
    pub(super) fn stale_candidate(&self, cid: i64, bid: i64) -> Result<()> {
        route(self.quickshell, self.fixture, self.values, cid, "right")?;
        wait("new pair picker", || {
            loaded(self.quickshell, self.fixture, self.values, cid)
        })?;
        select(self.quickshell, self.fixture, self.values, bid)?;
        sway(self.swaymsg, self.values, &format!("[con_id={bid}] kill"))?;
        wait("old partner closure", || {
            Ok(node_by_id(self.swaymsg, self.values, bid)?
                .is_none()
                .then_some(()))
        })?;
        click(self.quickshell, self.fixture, self.values, "Create Pair")?;
        wait("closed partner refusal", || {
            Ok(state(self.quickshell, self.fixture, self.values)?["error"]
                .as_str()
                .filter(|value| value.contains("no longer available"))
                .map(|_| ()))
        })?;
        Ok(())
    }
    pub(super) fn verify_refusal(&self, cid: i64, rid: i64) -> Result<Value> {
        thread::sleep(Duration::from_millis(300));
        let kept =
            node_by_id(self.swaymsg, self.values, cid)?.ok_or("Source missing after refusal")?;
        let restored = node_by_id(self.swaymsg, self.values, rid)?
            .ok_or("Replacement missing after refusal")?;
        let final_state = state(self.quickshell, self.fixture, self.values)?;
        require(
            kept["lumen_pair"]["id"].is_null()
                && restored["lumen_pair"]["id"].is_null()
                && final_state["current"].is_null(),
            "Closed candidate was silently replaced",
        )?;
        Ok(final_state)
    }
}
