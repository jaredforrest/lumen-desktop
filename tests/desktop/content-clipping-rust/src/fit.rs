use super::*;
impl Fixture {
    pub(super) fn fit_proof(&mut self, identity: i64) -> Result<Value> {
        let title = "System Settings";
        self.oversize(title, identity)?;
        let fitted = self.first_fit()?;
        let (after_fit, stable) = self.repeat_fit(title, &fitted)?;
        let mut proof = json!({"first":fitted,"repeat":stable,"window":after_fit});
        self.outputs_fit(title, identity, &mut proof)?;
        let duplicate_id = self.duplicate(title, identity, &mut proof)?;
        self.literal(duplicate_id, &mut proof)?;
        Ok(proof)
    }
    fn oversize(&self, title: &str, identity: i64) -> Result<()> {
        let before = self.window(title)?.ok_or("Settings window vanished")?;
        let pad_width =
            integer(&before["rect"]["width"])? - integer(&before["window_rect"]["width"])?;
        let pad_height = integer(&before["rect"]["height"])?
            + integer(&before["deco_rect"]["height"])?
            - integer(&before["window_rect"]["height"])?;
        self.ipc(&format!(
            "[con_id={identity}] resize set width {} px height {} px",
            1200 + pad_width,
            900 + pad_height
        ))?;
        self.wait_oversized(pad_width, pad_height)?;
        Ok(())
    }
    fn first_fit(&self) -> Result<Value> {
        let fitted = self.request_fit()?;
        let outcome = &fitted["fit"]["result"];
        require(
            outcome["supported"] == true && outcome["changed"] == true,
            "First fit did not change oversized client",
        )?;
        wait("fit size", || {
            let state = self.state()?;
            Ok((state["width"] == outcome["clientWidth"]
                && state["height"] == outcome["clientHeight"])
                .then_some(()))
        })?;
        let fitted = self.state()?;
        require(
            number(&outcome["outerWidth"])? <= number(&outcome["budgetWidth"])?
                && number(&outcome["outerHeight"])? <= number(&outcome["budgetHeight"])?,
            "Fit exceeds outer budget",
        )?;
        Ok(fitted)
    }
    fn repeat_fit(&self, title: &str, fitted: &Value) -> Result<(Value, Value)> {
        let after_fit = self.window(title)?.ok_or("Fitted window missing")?;
        let completed = self.repeat(&fitted)?;
        let stable = self.state()?;
        require(
            stable["fit"]["error"] == "" && stable["fit"]["result"]["changed"] == false,
            "Repeat fit was not stable",
        )?;
        require(
            integer(&stable["fit"]["completed"])? == completed + 1,
            "Repeated fit count changed unexpectedly",
        )?;
        require(
            self.window(title)?.ok_or("Stable window missing")?["rect"] == after_fit["rect"],
            "Repeated fit moved window",
        )?;
        Ok((after_fit, stable))
    }
}
impl Fixture {
    fn wait_oversized(&self, pad_width: i64, pad_height: i64) -> Result<()> {
        wait("oversized client", || {
            let state = self.state()?;
            let output = self.output("HEADLESS-1")?;
            Ok(
                ((integer(&state["width"])? + pad_width > integer(&output["rect"]["width"])? - 32)
                    && (integer(&state["height"])? + pad_height
                        > integer(&output["rect"]["height"])? - 150))
                    .then_some(()),
            )
        })?;
        Ok(())
    }
}
impl Fixture {
    fn request_fit(&self) -> Result<Value> {
        let completed = integer(&self.state()?["fit"]["completed"])?;
        self.shell("fitRepeated", &[])?;
        wait("first fit", || {
            let state = self.state()?;
            Ok(
                (integer(&state["fit"]["completed"])? > completed && state["fit"]["busy"] == false)
                    .then_some(()),
            )
        })?;
        let fitted = self.state()?;
        require(
            fitted["fit"]["error"] == "",
            format!("Fit failed: {fitted}"),
        )?;
        Ok(fitted)
    }
}
impl Fixture {
    fn repeat(&self, fitted: &Value) -> Result<i64> {
        let completed = integer(&fitted["fit"]["completed"])?;
        self.shell("fitRepeated", &[])?;
        wait("repeat fit", || {
            let state = self.state()?;
            Ok(
                (integer(&state["fit"]["completed"])? > completed && state["fit"]["busy"] == false)
                    .then_some(()),
            )
        })?;
        Ok(completed)
    }
}
