use super::*;
impl Picker<'_> {
    pub(super) fn check(
        &self,
        options: &Options,
        out: &Path,
        grim: &Path,
        cid: i64,
        bid: i64,
        rid: i64,
    ) -> Result<()> {
        self.create(options, cid, bid)?;
        self.management(out, grim, cid, bid)?;
        self.swap(cid)?;
        self.replace(cid, bid, rid)?;
        self.return_source(cid, rid)?;
        self.return_survivor(rid)?;
        self.stale_candidate(cid, bid)?;
        let final_state = self.verify_refusal(cid, rid)?;
        let log = fs::read_to_string(out.join("picker.log"))?;
        require(
            ![" WARN ", " ERROR ", "TypeError:", "ReferenceError:"]
                .iter()
                .any(|word| log.contains(word)),
            format!("QML warning or error: {log}"),
        )?;
        let checks = [
            "real layout menu captured source routing",
            "native create via production picker and physical Return",
            "overlay usable above full-screen pair",
            "swap exact identities",
            "reset division",
            "replace and restore old partner",
            "exit and survivor restore",
            "closed selected partner rejected without fallback",
        ];
        fs::write(
            out.join("result.json"),
            serde_json::to_vec_pretty(
                &json!({"passed":true,"source":cid,"partner":bid,"replacement":rid,"final":final_state,
                        "checks":checks}),
            )?,
        )?;
        println!("PASS real paired-window menu, picker and native lifecycle");
        Ok(())
    }

    fn create(&self, options: &Options, cid: i64, bid: i64) -> Result<()> {
        wait("initial picker state", || {
            Ok(
                (state(self.quickshell, self.fixture, self.values)?["visible"] == false)
                    .then_some(()),
            )
        })?;
        route(self.quickshell, self.fixture, self.values, cid, "left")?;
        wait("left pair picker", || {
            loaded(self.quickshell, self.fixture, self.values, cid)
        })?;
        select(self.quickshell, self.fixture, self.values, bid)?;
        require(
            state(self.quickshell, self.fixture, self.values)?["current"]["id"].as_i64()
                == Some(bid),
            "Partner selection changed",
        )?;
        call(&options.keyboard, &["-k", "Return"], self.values)?;
        wait("pair creation", || {
            Ok(
                (state(self.quickshell, self.fixture, self.values)?["visible"] == false)
                    .then_some(()),
            )
        })?;
        Ok(())
    }
    fn management(&self, out: &Path, grim: &Path, cid: i64, bid: i64) -> Result<()> {
        let paired =
            node_by_id(self.swaymsg, self.values, cid)?.ok_or("Source window disappeared")?;
        require(
            paired["lumen_pair"]["partner"].as_i64() == Some(bid)
                && paired["lumen_pair"]["side"] == "left",
            "Native pair identity or side differs",
        )?;
        route(self.quickshell, self.fixture, self.values, cid, "manage")?;
        wait("management picker", || {
            loaded(self.quickshell, self.fixture, self.values, cid)
        })?;
        call(
            grim,
            &[out
                .join("pair-management.png")
                .to_str()
                .ok_or("Screenshot path invalid")?],
            self.values,
        )?;
        Ok(())
    }
    fn swap(&self, cid: i64) -> Result<()> {
        click(self.quickshell, self.fixture, self.values, "Swap Sides")?;
        wait("side swap", || {
            Ok(loaded(self.quickshell, self.fixture, self.values, cid)?
                .filter(|state| state["source"]["pair"]["side"] == "right"))
        })?;
        sway(
            self.swaymsg,
            self.values,
            &format!("lumen_pair ratio {cid} 0.65"),
        )?;
        click(self.quickshell, self.fixture, self.values, "Reset Division")?;
        wait("division reset", || {
            let node = node_by_id(self.swaymsg, self.values, cid)?
                .ok_or("Source missing after division reset")?;
            let ratio = node["lumen_pair"]["ratio"].as_f64().unwrap_or(f64::NAN);
            Ok(((ratio - 0.5).abs() < 0.01
                && loaded(self.quickshell, self.fixture, self.values, cid)?.is_some())
            .then_some(()))
        })?;
        Ok(())
    }
    fn replace(&self, cid: i64, bid: i64, rid: i64) -> Result<()> {
        select(self.quickshell, self.fixture, self.values, rid)?;
        click(
            self.quickshell,
            self.fixture,
            self.values,
            "Replace Partner",
        )?;
        wait("partner replacement", || {
            Ok(
                (state(self.quickshell, self.fixture, self.values)?["visible"] == false)
                    .then_some(()),
            )
        })?;
        let kept = node_by_id(self.swaymsg, self.values, cid)?.ok_or("Kept window missing")?;
        let prior = node_by_id(self.swaymsg, self.values, bid)?.ok_or("Old partner missing")?;
        require(
            kept["lumen_pair"]["partner"].as_i64() == Some(rid)
                && prior["lumen_pair"]["id"].is_null(),
            "Replacement retained the wrong identities",
        )?;
        Ok(())
    }
}
