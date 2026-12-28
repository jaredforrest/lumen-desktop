use super::*;
impl Fixture {
    pub(super) fn literal(&mut self, duplicate_id: i64, proof: &mut Value) -> Result<()> {
        let literal_title = "Literal \"quote\"; [x] \\ café — Ω\nline";
        let before_literal = self.map_literal(&literal_title, duplicate_id)?;
        self.retired(&literal_title, before_literal)?;
        let literal_proof = self.fit_literal(&literal_title)?;
        self.verify_literal(&literal_title, &literal_proof)?;
        self.shell("hideAuxiliary", &[])?;
        wait("hide literal title", || {
            Ok(self.window(literal_title)?.is_none().then_some(()))
        })?;
        proof["ambiguousRejected"] = json!(true);
        proof["retiredContainerRejected"] = json!(true);
        proof["literalTitle"] = literal_proof;
        Ok(())
    }
    fn map_literal(&mut self, literal_title: &str, duplicate_id: i64) -> Result<Value> {
        self.shell("auxiliary", &[literal_title, &duplicate_id.to_string()])?;
        let literal = wait("literal title window", || {
            Ok(self.window(literal_title)?.filter(|window| {
                let state = self.state().ok();
                state.is_some_and(|state| {
                    window["window_rect"]["width"] == state["auxiliary"]["width"]
                        && window["window_rect"]["height"] == state["auxiliary"]["height"]
                })
            }))
        })?;
        require(
            integer(&literal["id"])? != duplicate_id,
            "Retired ID reused unexpectedly",
        )?;
        let before_literal = literal["rect"].clone();
        Ok(before_literal)
    }
    fn retired(&mut self, literal_title: &str, before_literal: Value) -> Result<()> {
        let completed = integer(&self.state()?["auxiliary"]["completed"])?;
        self.shell("fitAuxiliary", &[])?;
        wait("retired ID fit rejection", || {
            let state = self.state()?;
            Ok((integer(&state["auxiliary"]["completed"])? > completed
                && state["auxiliary"]["busy"] == false)
                .then_some(()))
        })?;
        require(
            self.state()?["auxiliary"]["error"]
                .as_str()
                .is_some_and(|e| !e.is_empty())
                && self
                    .window(literal_title)?
                    .ok_or("Literal window missing")?["rect"]
                    == before_literal,
            "Retired container was not rejected",
        )?;
        Ok(())
    }
    fn fit_literal(&mut self, literal_title: &str) -> Result<Value> {
        self.shell("auxiliary", &[literal_title, "0"])?;
        let completed = integer(&self.state()?["auxiliary"]["completed"])?;
        self.shell("fitAuxiliary", &[])?;
        wait("literal title fit", || {
            let state = self.state()?;
            Ok((integer(&state["auxiliary"]["completed"])? > completed
                && state["auxiliary"]["busy"] == false)
                .then_some(()))
        })?;
        let literal_proof = self.state()?["auxiliary"].clone();
        require(
            literal_proof["error"] == "" && literal_proof["result"]["changed"] == true,
            "Literal title fit failed",
        )?;
        Ok(literal_proof)
    }
    fn verify_literal(&mut self, literal_title: &str, literal_proof: &Value) -> Result<()> {
        wait("literal title fit dimensions", || {
            let state = self.state()?;
            Ok(
                (state["auxiliary"]["width"] == literal_proof["result"]["clientWidth"]
                    && state["auxiliary"]["height"] == literal_proof["result"]["clientHeight"])
                    .then_some(()),
            )
        })?;
        require(
            literal_proof["result"]["pid"]
                == self
                    .window(literal_title)?
                    .ok_or("Literal window missing")?["pid"],
            "Literal title PID mismatch",
        )?;
        Ok(())
    }
}
