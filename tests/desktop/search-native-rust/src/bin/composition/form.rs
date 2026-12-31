use super::*;
impl Input<'_> {
    pub(super) fn open_form(&mut self) -> Result<()> {
        self.f.call(
            "quickshell",
            &[
                "ipc",
                "--pid",
                &self.pid.to_string(),
                "call",
                "composition",
                "openForm",
            ],
        )?;
        wait("real production form editor focused", 10, || {
            let v = state(self.f, self.pid)?;
            Ok((v["focus"] == true && v["query"] == "sftp://example.invalid/").then_some(()))
        })?;
        self.send("p")?;
        wait("real production form preedit", 10, || {
            Ok((state(self.f, self.pid)?["composing"] == true).then_some(()))
        })?;
        Ok(())
    }
    pub(super) fn enter(&mut self) -> Result<Value> {
        let form_before = state(self.f, self.pid)?;
        self.key(28)?;
        wait(
            "actual form editor received candidate confirmation",
            5,
            || {
                Ok((state(self.f, self.pid)?["keys"]["presses"].as_u64()
                    > form_before["keys"]["presses"].as_u64())
                .then_some(()))
            },
        )?;
        let form_after = state(self.f, self.pid)?;
        ensure(
            form_after["networkSubmits"] == 0 && form_after["query"] == form_before["query"],
            format!("Candidate Enter submitted actual form: {form_after}"),
        )?;
        Ok(form_after)
    }
    pub(super) fn cancel(&mut self, form_after: Value) -> Result<()> {
        let presses = form_after["keys"]["presses"]
            .as_u64()
            .ok_or("form key witness")?;
        self.key(1)?;
        wait("actual popup editor received composing Escape", 5, || {
            Ok((state(self.f, self.pid)?["keys"]["presses"]
                .as_u64()
                .is_some_and(|n| n > presses))
            .then_some(()))
        })?;
        let escaped = state(self.f, self.pid)?;
        ensure(
            escaped["formVisible"] == true
                && escaped["focus"] == true
                && escaped["networkSubmits"] == 0,
            format!("Composing Escape closed actual modal form: {escaped}"),
        )?;
        Ok(())
    }
    pub(super) fn submit(&mut self) -> Result<()> {
        self.send("c")?;
        let address = "sftp://example.invalid/café é 😀 日本語";
        wait("real form commit without accepted side effect", 10, || {
            let v = state(self.f, self.pid)?;
            Ok(
                (v["composing"] == false && v["query"] == address && v["networkSubmits"] == 0)
                    .then_some(()),
            )
        })?;
        self.key(28)?;
        wait(
            "next ordinary Enter submits actual form exactly once",
            10,
            || {
                let v = state(self.f, self.pid)?;
                Ok((v["networkSubmits"] == 1 && v["submittedAddress"] == address).then_some(()))
            },
        )?;
        self.checks.push(json!({"case":"actual production TextField candidate Enter commit then ordinary accepted once",
                    "state":state(self.f,self.pid)?}));
        Ok(())
    }
}
