use super::{
    BTreeMap, Core, Effects, File, Focus, HashSet, OpenOptions, OpenOptionsExt, PathBuf,
    PermissionsExt, Result, Value, Write, encode_uri, fs, json, restore_history, timestamp_ns,
};
impl Core {
    pub fn new(
        directory: PathBuf,
        policies: BTreeMap<String, String>,
        initial_dnd: bool,
    ) -> Result<Self> {
        fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
        let history = restore_history(&directory.join("history.json"), initial_dnd)?;
        let focus_path = directory.join("focus.json");
        let fresh = !focus_path.exists();
        let mut focus = Focus::new(focus_path)?;
        if fresh && history.dnd {
            focus.command(&json!({"profile":"quiet"}))?;
        }
        let dnd = focus.active();
        let core = Self {
            directory,
            rows: history.rows,
            dnd,
            next_id: history.next_id,
            policies,
            focus,
        };
        core.save()?;
        Ok(core)
    }
    pub fn state(&self) -> Value {
        let rows = self
            .rows
            .iter()
            .map(|row| {
                let mut data = serde_json::to_value(row).unwrap_or(Value::Null);
                if let Some(value) = data.as_object_mut() {
                    value.remove("sender");
                }
                data
            })
            .collect::<Vec<_>>();
        json!({"ready":true,"dnd":self.dnd,"focus":self.focus.state(),"policies":self.policies,"rows":rows})
    }
    pub fn save(&self) -> Result<()> {
        let file = self.directory.join("history.json");
        let rows=self.rows.iter().filter(|row|!row.transient).map(|row|json!({
            "id":row.id,"app":row.app,"desktop":row.desktop,"summary":row.summary,"body":row.body,
            "icon":row.icon,"image":row.image,"urgency":row.urgency,"resident":row.resident,
            "transient":row.transient,"timestamp":row.timestamp,"unread":row.unread
        })).collect::<Vec<_>>();
        let contents =
            json!({"version":1,"nextId":self.next_id,"dnd":self.dnd,"rows":rows}).to_string();
        let temp = self
            .directory
            .join(format!("history-{}.tmp", timestamp_ns()?));
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        output
            .write_all(contents.as_bytes())
            .map_err(|e| e.to_string())?;
        output.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&temp, &file).map_err(|e| e.to_string())?;
        let directory = File::open(&self.directory).map_err(|e| e.to_string())?;
        directory.sync_all().map_err(|e| e.to_string())?;
        let used = self
            .rows
            .iter()
            .map(|row| row.image.as_str())
            .collect::<HashSet<_>>();
        for entry in fs::read_dir(&self.directory).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("image-"))
                && path.extension().is_some_and(|ext| ext == "png")
                && !used.contains(encode_uri(&path).as_str())
            {
                let _ = fs::remove_file(path);
            }
        }
        Ok(())
    }
    pub(super) fn close_index(
        &mut self,
        index: usize,
        reason: u32,
        keep: bool,
        effects: &mut Effects,
    ) {
        let row = &mut self.rows[index];
        let active = row.active;
        let id = row.id;
        let transient = row.transient;
        row.active = false;
        row.actions.clear();
        row.banner = false;
        row.deadline = 0.;
        row.banner_deadline = 0.;
        row.held = None;
        row.held_by = None;
        if !keep || transient {
            self.rows.remove(index);
        }
        if active {
            effects.closed.push((id, reason));
        }
        effects.changed = true;
    }
}
