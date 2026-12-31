use super::*;
impl Input<'_> {
    pub(super) fn tooltip(&mut self) -> Result<()> {
        reset(self.f, self.pid)?;
        self.send("g")?;
        wait("second grabbed preedit", 10, || {
            Ok((state(self.f, self.pid)?["composing"] == true).then_some(()))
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
        wait(
            "actual tooltip visible during grabbed composition",
            10,
            || Ok((state(self.f, self.pid)?["tooltip"] == true).then_some(())),
        )?;
        Ok(())
    }
    pub(super) fn escape(&mut self) -> Result<()> {
        let closed = state(self.f, self.pid)?["closed"].clone();
        self.key(1)?;
        wait("first Escape cancels only preedit", 10, || {
            let v = state(self.f, self.pid)?;
            Ok(
                (v["composing"] == false && v["closed"] == closed && v["tooltip"] == true)
                    .then_some(()),
            )
        })?;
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
        self.send("r")?;
        self.key(1)?;
        ensure(
            state(self.f, self.pid)?["closed"].as_u64() == closed.as_u64().map(|n| n + 1),
            "second Escape did not close overlay once",
        )?;
        self.checks.push(
            json!({"case":"candidate Escape then ordinary Escape","state":state(self.f,self.pid)?}),
        );
        Ok(())
    }
    pub(super) fn dead_key(&mut self) -> Result<()> {
        reset(self.f, self.pid)?;
        self.key(13)?;
        self.key(18)?;
        wait("German acute dead key plus e", 10, || {
            Ok((state(self.f, self.pid)?["query"] == "é").then_some(()))
        })?;
        self.checks.push(
        json!({"case":"actual German dead acute plus e composes once","state":state(self.f,self.pid)?}),
    );
        Ok(())
    }
    pub(super) fn altgr(&mut self) -> Result<()> {
        reset(self.f, self.pid)?;
        self.command("k 100 1")?;
        self.command("m 128 0")?;
        self.key(16)?;
        self.command("k 100 0")?;
        self.command("m 0 0")?;
        wait("German AltGr q text", 10, || {
            Ok((state(self.f, self.pid)?["query"] == "@").then_some(()))
        })?;
        ensure(
            !self.global.exists(),
            "AltGr invoked Ctrl+Alt global shortcut",
        )?;
        let altgr = state(self.f, self.pid)?;
        ensure(
            altgr["keys"]["text"] == "@"
                && altgr["keys"]["modifiers"]
                    .as_u64()
                    .is_some_and(|value| value & 0x0c000000 == 0),
            format!("AltGr translated text exposed Ctrl/Alt command modifiers: {altgr}"),
        )?;
        self.checks.push(json!({"case":"actual German Mod5 AltGr text and zero Ctrl+Alt action",
                    "state":state(self.f,self.pid)?}));
        Ok(())
    }
    pub(super) fn shortcut(&mut self) -> Result<()> {
        self.command("m 12 0")?;
        self.key(16)?;
        self.command("m 0 0")?;
        wait("global shortcut positive control", 10, || {
            Ok(self.global.exists().then_some(()))
        })?;
        self.checks.push(
            json!({"case":"actual Ctrl+Alt positive control triggers configured global action"}),
        );
        Ok(())
    }
}
