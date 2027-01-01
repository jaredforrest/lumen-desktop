use super::transfer::TransferMode;
use super::{
    JobResult, Jobs, OpenOptions, OpenOptionsExt, Path, PathBuf,
    UndoEntry, UndoRecord, Value, Write, archive, env, fs, json, local_path,
    quote_path, restore_info, snapshot, trash_root, unix_date, uuid,
};
impl Jobs {
    pub(super) fn perform(
        &self,
        id: &str,
        data: &Value,
        action: &str,
        path: &Path,
        records: &mut Vec<UndoEntry>,
    ) -> JobResult<Option<PathBuf>> {
        let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
        if path == Path::new("/") || path == home {
            return Err("This location cannot be modified".into());
        }
        match action {
            "extract" => {
                let mut current = PathBuf::new();
                archive::extract(&path, |entry,count| {
                                    self.check(id)?;
                                    if count>0 {self.add_bytes(id,count);}
                                    if current!=entry {
                                        self.update(id,
                                            json!({"current":entry.file_name().unwrap_or_default().to_string_lossy()}));
                                        current=entry.to_owned();}
                                    Ok(())
                                }).map(Some)
            }

            "copy" | "move" => self.transfer_item(id, data, path, action, records),
            "trash" => self.trash(id, path),
            "restore" => self.restore(id, data, path),
            _ => Err("Unknown file operation".into()),
        }
    }
    fn transfer_item(
        &self,
        id: &str,
        data: &Value,
        path: &Path,
        action: &str,
        records: &mut Vec<UndoEntry>,
    ) -> JobResult<Option<PathBuf>> {
        let destination = local_path(data["destination"].as_str().ok_or("Missing destination")?)?
            .join(path.file_name().ok_or("Invalid source name")?);
        let transfer = self.transfer_captured(
            id,
            &path,
            &destination,
            match action {
                "move" => TransferMode::Move,
                "copy" => TransferMode::CopyWithUndo,
                _ => return Err("Unknown file operation".into()),
            },
            data["conflict"].as_str().unwrap_or("skip"),
        )?;
        let target = transfer.destination;
        if let Some(record) = transfer.undo {
            records.push(UndoEntry::Copy(record));
            if records.len() > 20 {
                records.remove(0);
            }
        }
        if let Some(warning) = transfer.warning {
            self.update(id,
                json!({
                        "undoWarning":
                        format!(
                        "{warning}. Earlier eligible Undo history, if any, remains available by its named item.")}));
        }
        if action == "move" {
            records.push(UndoEntry::Move(UndoRecord {
                source: path.to_owned(),
                expected: snapshot(&target)?,
                destination: target.clone(),
            }));
        }
        Ok(Some(target))
    }
    fn trash(&self, id: &str, path: &Path) -> JobResult<Option<PathBuf>> {
        let root = trash_root()?;
        fs::create_dir_all(root.join("files")).map_err(|error| error.to_string())?;
        fs::create_dir_all(root.join("info")).map_err(|error| error.to_string())?;
        let name = uuid()?;
        let stored = root.join("files").join(&name);
        let info = root.join("info").join(format!("{name}.trashinfo"));
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&info)
            .map_err(|error| error.to_string())?;
        let date = unix_date()?;
        write!(
            output,
            "[Trash Info]\nPath={}\nDeletionDate={date}\n",
            quote_path(&path.to_string_lossy())
        )
        .map_err(|error| error.to_string())?;
        output.flush().map_err(|error| error.to_string())?;
        output.sync_all().map_err(|error| error.to_string())?;
        if let Err(error) = self.transfer(id, &path, &stored, true, "skip") {
            if fs::symlink_metadata(&stored).is_err() {
                let _ = fs::remove_file(info);
            }
            return Err(error);
        }
        Ok(None)
    }
    fn restore(&self, id: &str, data: &Value, path: &Path) -> JobResult<Option<PathBuf>> {
        let row = restore_info(&path)?.ok_or("Trash record is no longer available")?;
        let destination = local_path(
            row["original"]
                .as_str()
                .ok_or("Invalid Trash destination")?,
        )?;
        if !destination.parent().is_some_and(Path::is_dir) {
            return Err("The original parent folder no longer exists".into());
        }
        let target = self.transfer(
            id,
            &path,
            &destination,
            true,
            data["conflict"].as_str().unwrap_or("skip"),
        )?;
        fs::remove_file(row["trashInfo"].as_str().ok_or("Invalid Trash record")?)
            .map_err(|error| error.to_string())?;
        Ok(Some(target))
    }
}
