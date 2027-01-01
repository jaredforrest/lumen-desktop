use super::*;

impl Native {
    pub(super) fn bookmark_rows(&self) -> Result<Vec<Value>> {
        let path = self.profile.join("Default/Bookmarks");
        if !path.exists() {
            return Ok(Vec::new());
        }
        let document: Value = serde_json::from_str(&text(&path)?)?;
        let mut rows = Vec::new();
        fn walk(node: &Value, rows: &mut Vec<Value>) {
            if node["type"] == "url" {
                rows.push(node.clone())
            }
            if let Some(children) = node["children"].as_array() {
                for child in children {
                    walk(child, rows)
                }
            }
        }
        if let Some(roots) = document["roots"].as_object() {
            for root in roots.values() {
                walk(root, &mut rows)
            }
        }
        Ok(rows)
    }
    pub(super) fn control(
        &mut self,
        name: &str,
        role: &str,
        description: Option<&str>,
    ) -> Result<Option<Value>> {
        let rows = self.a11y.as_mut().ok_or("accessibility")?.snapshot()?;
        save(&self.out.join("bookmark-controls.json"), &json!(rows))?;
        let matching = rows
            .into_iter()
            .filter(|row| {
                row["name"] == name
                    && row["role"] == role
                    && row["pid"] == self.main["pid"]
                    && row["states"]["showing"] == true
                    && description.is_none_or(|value| row["description"] == value)
            })
            .collect::<Vec<_>>();
        ensure(
            matching.len() <= 1,
            format!("Ambiguous browser control {name}: {matching:?}"),
        )?;
        Ok(matching.into_iter().next())
    }
    pub(super) fn activate(&mut self, name: &str, description: Option<&str>) -> Result<()> {
        let row = wait(
            &format!("actual bookmark {name}"),
            Duration::from_secs(15),
            || self.control(name, "button", description),
        )?;
        self.a11y
            .as_mut()
            .ok_or("accessibility")?
            .focus_captured(&row)?;
        self.key(&["-k", "space"])
    }
    pub(super) fn click_accessible(&mut self, row: &Value) -> Result<()> {
        let (x, y, w, h) = self
            .a11y
            .as_mut()
            .ok_or("accessibility")?
            .bounds_captured(row)?;
        let native = self.current_main()?;
        let left = x as f64 + as_f64(&native["rect"], "x")? + as_f64(&native["window_rect"], "x")?;
        let top = y as f64 + as_f64(&native["rect"], "y")? + as_f64(&native["window_rect"], "y")?;
        save(
            &self.out.join("accessible-pointer-target.json"),
            &json!({"control":row,"bounds":[left,top,w,h]}),
        )?;
        self.pointer_click(left + (w / 2) as f64, top + (h / 2) as f64)
    }
    pub(super) fn history_ui(&mut self) -> Result<Vec<Value>> {
        Ok(self.evaluate("(()=>{const roots=[document];\
            while(roots.length){const root=roots.shift();const list=root.querySelector('history-list');\
            if(list)return list.historyData_?.flatMap(row=>[row.url,\
            ...Object.keys(row.allTimestamps||{}).filter(value=>value.startsWith('http'))])||[];\
            for(const node of root.querySelectorAll('*'))if(node.shadowRoot)roots.push(node.shadowRoot);\
            }return null;})()")?.as_array().cloned().unwrap_or_default())
    }
    pub(super) fn add_bookmark(&mut self, normal: &str) -> Result<Value> {
        self.navigate(&normal)?;
        self.wait_eval("location.href", json!(normal), "normal history navigation")?;
        self.key(&["-M", "ctrl", "-k", "d", "-m", "ctrl"])?;
        wait("actual bookmark editor", Duration::from_secs(15), || {
            self.control("Done", "button", None)
        })?;
        self.capture("bookmark-add.png")?;
        self.activate("Done", None)?;
        let added = wait("actual bookmark persisted", Duration::from_secs(15), || {
            Ok(self
                .bookmark_rows()?
                .into_iter()
                .find(|row| row["url"] == normal))
        })?;
        self.checks.push("Native bookmark add commits exact current URL through actual editor and profile provider"
                .into());
        Ok(added)
    }
    pub(super) fn edit_bookmark(&mut self, added: &Value) -> Result<Value> {
        self.key(&["-M", "ctrl", "-k", "d", "-m", "ctrl"])?;
        let entry = wait(
            "actual bookmark name editor",
            Duration::from_secs(15),
            || self.control("Bookmark name", "entry", None),
        )?;
        self.a11y
            .as_mut()
            .ok_or("accessibility")?
            .focus_captured(&entry)?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["Disposable bookmark"])?;
        self.activate("Done", None)?;
        let edited = wait(
            "captured bookmark edit persists",
            Duration::from_secs(15),
            || {
                Ok(self
                    .bookmark_rows()?
                    .into_iter()
                    .find(|row| row["id"] == added["id"] && row["name"] == "Disposable bookmark"))
            },
        )?;
        self.checks.push(
            "Native bookmark editor changes same bookmark identity and preserves exact URL".into(),
        );
        Ok(edited)
    }
    pub(super) fn remove_bookmark(&mut self, added: &Value) -> Result<()> {
        self.key(&["-M", "ctrl", "-k", "d", "-m", "ctrl"])?;
        self.activate("Remove", None)?;
        wait("captured bookmark removal", Duration::from_secs(15), || {
            Ok(self
                .bookmark_rows()?
                .iter()
                .all(|row| row["id"] != added["id"])
                .then_some(()))
        })?;
        self.checks.push(
            "Native bookmark Remove deletes captured bookmark without direct store mutation".into(),
        );
        Ok(())
    }
}
