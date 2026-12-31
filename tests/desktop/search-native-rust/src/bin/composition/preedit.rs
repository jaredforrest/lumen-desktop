use super::*;
impl Input<'_> {
    pub(super) fn begin(&mut self) -> Result<()> {
        self.send("p")?;
        wait("real preedit visible", 10, || {
            let v = state(self.f, self.pid)?;
            Ok((v["composing"] == true && v["preedit"] == "にほん").then_some(()))
        })?;
        self.f.call(
            "quickshell",
            &[
                "ipc",
                "--pid",
                &self.pid.to_string(),
                "call",
                "composition",
                "showTip",
            ],
        )?;
        wait("actual tooltip visible beside composing editor", 10, || {
            Ok((state(self.f, self.pid)?["tooltip"] == true).then_some(()))
        })?;
        Ok(())
    }
    pub(super) fn ungrabbed(&mut self) -> Result<()> {
        let before = state(self.f, self.pid)?;
        for code in [108, 103, 28, 1] {
            let presses = state(self.f, self.pid)?["keys"]["presses"]
                .as_u64()
                .ok_or("actual key witness")?;
            self.key(code)?;
            wait(
                "physical press reached actual editor before assertion",
                5,
                || {
                    Ok((state(self.f, self.pid)?["keys"]["presses"]
                        .as_u64()
                        .is_some_and(|n| n > presses))
                    .then_some(()))
                },
            )?;
            let after = state(self.f, self.pid)?;
            ensure(
                after["selected"] == before["selected"]
                    && after["closed"] == before["closed"]
                    && after["launches"] == before["launches"]
                    && after["query"] == before["query"]
                    && after["tooltip"] == true,
                format!("Preedit key {code} escaped editor: {after}"),
            )?;
        }
        self.checks.push(json!({"case":"actual preedit protects ungrabbed Enter Escape Up Down",
                    "state":state(self.f,self.pid)?}));
        Ok(())
    }
    pub(super) fn unicode(&mut self) -> Result<()> {
        self.f.call(
            "quickshell",
            &[
                "ipc",
                "--pid",
                &self.pid.to_string(),
                "call",
                "composition",
                "hideTip",
            ],
        )?;
        self.send("c")?;
        wait("actual Unicode commit", 10, || {
            let v = state(self.f, self.pid)?;
            Ok((v["composing"] == false && v["query"] == "café é 😀 日本語").then_some(()))
        })?;
        self.checks
        .push(json!({"case":"actual commit preserves Unicode codepoints","state":state(self.f,self.pid)?}));
        Ok(())
    }
    pub(super) fn arrows(&mut self) -> Result<()> {
        reset(self.f, self.pid)?;
        self.send("g")?;
        wait("grabbed preedit", 10, || {
            Ok((state(self.f, self.pid)?["composing"] == true).then_some(()))
        })?;
        let candidate_before = state(self.f, self.pid)?;
        for code in [108, 103] {
            self.key(code)?;
            wait("actual candidate provider consumed arrow", 5, || {
                Ok(fs::read_to_string(self.f.out.join("input-method.log"))?
                    .contains(&format!("candidate arrow {code}"))
                    .then_some(()))
            })?;
            let after = state(self.f, self.pid)?;
            ensure(
                after["selected"] == candidate_before["selected"]
                    && after["closed"] == candidate_before["closed"]
                    && after["launches"] == candidate_before["launches"]
                    && after["keys"]["presses"] == candidate_before["keys"]["presses"],
                format!("Grabbed candidate arrow escaped provider: {after}"),
            )?;
        }
        Ok(())
    }
    pub(super) fn commit(&mut self) -> Result<()> {
        self.key(28)?;
        wait("first Enter commits candidate only", 10, || {
            let v = state(self.f, self.pid)?;
            Ok((v["query"] == "日本語"
                && v["composing"] == false
                && v["closed"] == 0
                && v["launches"] == 0)
                .then_some(()))
        })?;
        self.send("r")?;
        self.key(28)?;
        wait(
            "second Enter opens matching committed Japanese result once",
            10,
            || Ok((state(self.f, self.pid)?["launches"] == 1).then_some(())),
        )?;
        self.checks.push(json!({"case":"first Enter commits candidate; second opens actual matching result once",
                    "state":state(self.f,self.pid)?}));
        Ok(())
    }
    pub(super) fn ordinary(&mut self) -> Result<()> {
        reset(self.f, self.pid)?;
        self.key(108)?;
        ensure(
            state(self.f, self.pid)?["selected"] == 1,
            "ordinary Down did not select second result",
        )?;
        self.key(28)?;
        wait("ordinary Enter launches once", 10, || {
            Ok((state(self.f, self.pid)?["launches"] == 2).then_some(()))
        })?;
        self.checks.push(json!({"case":"candidate Enter owned; post-composition Down Enter unchanged",
                    "state":state(self.f,self.pid)?}));
        Ok(())
    }
}
