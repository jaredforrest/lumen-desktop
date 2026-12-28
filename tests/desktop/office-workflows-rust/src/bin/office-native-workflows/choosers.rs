use super::*;
impl Native {
    pub(super) fn owned_choosers(&self) -> Result<Vec<Value>> {
        let backend = self.facts["privateChooser"]["backendPid"]
            .as_i64()
            .ok_or("Chooser backend PID missing")?;
        let tree = self.tree()?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok(all
            .into_iter()
            .filter(|node| {
                node["pid"] == backend
                    && ["con", "floating_con"].contains(&node["type"].as_str().unwrap_or(""))
                    && node["rect"]["width"].as_i64().is_some_and(|w| w > 0)
            })
            .cloned()
            .collect())
    }
    pub(super) fn chooser(&self) -> Result<Value> {
        wait("exact owned standard chooser maps and gains focus", || {
            Ok(self
                .owned_choosers()?
                .into_iter()
                .find(|n| n["focused"] == true))
        })
    }
    pub(super) fn chooser_absent(&self, id: &Value) -> Result<()> {
        wait("captured chooser retires", || {
            Ok((!self.owned_choosers()?.iter().any(|n| n["id"] == *id)).then_some(()))
        })
    }
    pub(super) fn new_text(&mut self) -> Result<Value> {
        match self.options.app.as_str() {
            "writer" => self.tool("get_text", None),
            "sheet" => self.tool("get_cell", Some(json!({"cell":"Sheet1!A1"}))),
            _ => self.tool("inspect_slide", Some(json!({"index":0}))),
        }
    }
    pub(super) fn new_retained(&mut self, expected: &str, marker: &str) -> Result<()> {
        let info = self.control_command(if self.options.app == "writer" {
            "file.info"
        } else {
            "document.inspect"
        })?;
        ensure(
            info["dirty"] == true
                && (info["path"].is_null() || info["path"] == "")
                && serde_json::to_string(&self.new_text()?)?.contains(marker)
                && sha(&self.source)? == expected,
            "New unsaved document was not retained",
        )
    }
    pub(super) fn picker_capture(&mut self) -> Result<Value> {
        let content = live::snapshot(
            self.control.as_mut().ok_or("Control unavailable")?,
            "writer",
        )?;
        Ok(json!({"content":content,"info":self.control_command("file.info")?}))
    }
    pub(super) fn picker_same(&mut self, expected: &Value, source_hash: &str) -> Result<()> {
        let actual = self.picker_capture()?;
        ensure(
            actual["content"] == expected["content"]
                && actual["info"]["path"] == expected["info"]["path"]
                && actual["info"]["dirty"] == expected["info"]["dirty"]
                && sha(&self.source)? == source_hash,
            "Late chooser changed the active document or saved source",
        )
    }
    pub(super) fn picker_reopen(&mut self) -> Result<()> {
        self.tool("open_document", Some(json!({"path":self.source})))?;
        wait("owned source reopens cleanly", || {
            let info = self.control_command("file.info")?;
            Ok(
                (info["path"] == self.source.display().to_string() && info["dirty"] == false)
                    .then_some(()),
            )
        })
    }
    pub(super) fn picker_ask(&mut self, opening: bool) -> Result<Value> {
        wait("exact document owns focus before chooser", || {
            let native = self.native()?;
            Ok(native.filter(|row| row["id"] == self.window["id"] && row["focused"] == true))
        })?;
        if opening {
            self.key(&["-M", "ctrl", "-k", "o", "-m", "ctrl"])?;
        } else {
            self.key(&["-k", "F12"])?;
        }
        let node = self.chooser()?;
        let ui = self.app_ui()?;
        if let Some(open) = ui.get("fileDialogOpen") {
            ensure(open == true, "Provider did not acknowledge pending chooser")?;
        }
        self.set_fact("chooserOwnerLastPending", json!({"window":node,"ui":ui}));
        Ok(node)
    }
    pub(super) fn picker_choose(
        &mut self,
        node: &Value,
        target: &Path,
        opening: bool,
    ) -> Result<Value> {
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["--", target.to_str().ok_or("Chooser target path")?])?;
        if opening {
            self.key(&["-k", "Tab"])?;
        }
        self.key(&["-k", "Return"])?;
        self.chooser_absent(&node["id"])?;
        wait("provider acknowledges chooser callback", || {
            let value = self.app_ui()?;
            Ok((value["fileDialogOpen"] == false).then_some(value))
        })
    }
}
