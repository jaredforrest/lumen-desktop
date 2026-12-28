use super::*;
impl Fixture {
    pub(super) fn outputs_fit(
        &mut self,
        title: &str,
        identity: i64,
        proof: &mut Value,
    ) -> Result<()> {
        let small = self.move_smaller(identity)?;
        self.check_small(&small["fit"]["result"])?;
        let (small, small_window) = self.capture_smaller(&title, identity)?;
        let returned = self.return_output(identity, &small)?;
        proof["smallerOutput"] = json!({"state":small,"window":small_window});
        proof["returnOutput"] = returned;
        Ok(())
    }
    fn move_smaller(&mut self, identity: i64) -> Result<Value> {
        let before_move = self.move_window(identity)?;
        let small = self.state()?;
        require(small["fit"]["error"] == "", "Smaller output fit failed")?;
        require(
            integer(&small["width"])? < integer(&before_move["width"])?
                || integer(&small["height"])? < integer(&before_move["height"])?,
            "Smaller output did not shrink client",
        )?;
        Ok(small)
    }
    fn check_small(&mut self, small_outcome: &Value) -> Result<()> {
        wait("smaller fit size", || {
            let state = self.state()?;
            Ok((state["width"] == small_outcome["clientWidth"]
                && state["height"] == small_outcome["clientHeight"])
                .then_some(()))
        })?;
        let output = self.output("HEADLESS-2")?;
        require(
            number(&small_outcome["outerWidth"])? <= number(&output["rect"]["width"])? - 32.0
                && number(&small_outcome["outerHeight"])?
                    <= number(&output["rect"]["height"])? - 150.0,
            "Smaller output exceeds budget",
        )?;
        Ok(())
    }
    fn capture_smaller(&mut self, title: &str, identity: i64) -> Result<(Value, Value)> {
        let small = self.state()?;
        let small_window = self.window(title)?.ok_or("Smaller output window missing")?;
        require(
            integer(&small_window["id"])? == identity,
            "Window identity changed on smaller output",
        )?;
        self.call(
            "grim",
            &[
                "-o",
                "HEADLESS-2",
                "-s",
                "1.25",
                self.options
                    .output
                    .join("fit-small-output.png")
                    .to_str()
                    .ok_or("Screenshot path")?,
            ],
        )?;
        Ok((small, small_window))
    }
    fn return_output(&mut self, identity: i64, small: &Value) -> Result<Value> {
        let completed = integer(&small["fit"]["completed"])?;
        self.ipc(&format!(
            "[con_id={identity}] move container to output HEADLESS-1"
        ))?;
        wait("return output fit", || {
            let state = self.state()?;
            Ok((state["screen"] == "HEADLESS-1"
                && integer(&state["fit"]["completed"])? > completed
                && state["fit"]["busy"] == false)
                .then_some(()))
        })?;
        let returned = self.state()?;
        require(returned["fit"]["error"] == "", "Return output fit failed")?;
        require(
            returned["width"] == small["width"] && returned["height"] == small["height"],
            "Return output changed client size",
        )?;
        Ok(returned)
    }
}
impl Fixture {
    fn move_window(&mut self, identity: i64) -> Result<Value> {
        let before_move = self.state()?;
        let completed = integer(&before_move["fit"]["completed"])?;
        self.ipc(&format!(
            "[con_id={identity}] move container to output HEADLESS-2"
        ))?;
        wait("fit smaller output", || {
            let state = self.state()?;
            Ok((state["screen"] == "HEADLESS-2"
                && integer(&state["fit"]["completed"])? > completed
                && state["fit"]["busy"] == false)
                .then_some(()))
        })?;
        Ok(before_move)
    }
}
