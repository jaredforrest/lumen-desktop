use super::*;

fn node(tree: &Value, pid: u32) -> Option<Value> {
    if tree["pid"].as_u64() == Some(pid as u64) && tree["name"] == "Clock return target" {
        return Some(tree.clone());
    }
    for k in ["nodes", "floating_nodes"] {
        for v in tree[k].as_array().into_iter().flatten() {
            if let Some(row) = node(v, pid) {
                return Some(row);
            }
        }
    }
    None
}

impl Clock {
    pub(super) fn state(&self) -> Result<Value> {
        let raw = self.f.call(
            "quickshell",
            &["-p", &s(&self.source), "ipc", "call", "clockAudit", "state"],
        )?;
        let v: Value = serde_json::from_str(&raw)?;
        fs::write(
            self.f.out.join("last-state.json"),
            serde_json::to_vec_pretty(&v)?,
        )?;
        Ok(v)
    }
    pub(super) fn client_node(&self) -> Result<Option<Value>> {
        Ok(node(&self.f.tree()?, self.client))
    }
    pub(super) fn cursor(&mut self, x: i64, y: i64) -> Result<()> {
        self.f.call(
            "swaymsg",
            &[
                "seat",
                "seat0",
                "cursor",
                "set",
                &x.to_string(),
                &y.to_string(),
            ],
        )?;
        self.f.write(self.pointer, "m 0.5 0.5\n")
    }
    pub(super) fn click(&mut self, hover: bool) -> Result<()> {
        let r = self.state()?["bar"]["clock"].clone();
        let (x, y, w, h) = (
            r["x"].as_f64().ok_or("x")?,
            r["y"].as_f64().ok_or("y")?,
            r["w"].as_f64().ok_or("w")?,
            r["h"].as_f64().ok_or("h")?,
        );
        ensure(w > 0. && h > 0., "Invalid clock rect")?;
        self.cursor((x + w / 2.) as i64, (y + h / 2.) as i64)?;
        if hover {
            if wait("physical clock hover", 15, || {
                Ok(self.state()?["bar"]["clock"]["hovered"]
                    .as_bool()
                    .filter(|v| *v))
            })
            .is_err()
            {
                self.f
                    .capture(&self.f.out.join("pointer-failure.png"), &[])?;
                fs::write(
                    self.f.out.join("pointer-failure-seats.json"),
                    self.f.call("swaymsg", &["-r", "-t", "get_seats"])?,
                )?;
                return Err(fail("Clock hover acknowledgement failed"));
            }
        }
        self.f.write(self.pointer, "p\nr\n")
    }
    pub(super) fn opened(&self) -> Result<Option<Value>> {
        let v = self.state()?;
        let bar = &v["bar"];
        let cal = &bar["layout"]["calendar"];
        Ok((bar["menu"] == "Date" && cal["events"] == 1 && cal["busy"] == false).then_some(v))
    }
    pub(super) fn closed(&self) -> Result<Option<()>> {
        Ok((self.state()?["bar"]["menu"] == "").then_some(()))
    }
}
