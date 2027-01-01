use super::{
    AsRawFd, Budget, Deletion, Facts, File, JobResult, Ordering, OsStr, capture, delete_tree,
    directory, json, mkdir_at, name, observed, remove_at, rename_exact,
};
impl Deletion<'_> {
    fn recheck(&self) -> JobResult<()> {
        let Self {
            service,
            deadline,
            captured,
            files,
            info,
            ..
        } = self;
        if service.stop.load(Ordering::SeqCst) {
            return Err("Deletion stopped; remaining contents were kept".into());
        }
        let mut budget = Budget {
            nodes: 0,
            bytes: 0,
            manifest_bytes: 0,
            deadline: *deadline,
        };
        let current = capture((files, info), &captured.name, self.mount, &mut budget, None)?;
        if current != **captured {
            return Err("Trash contents changed after confirmation; review them again".into());
        }
        Ok(())
    }

    fn stage_payload(&mut self, stage: &File) -> JobResult<Facts> {
        let captured = self.captured;
        rename_exact(&captured.name, self.files, "data", &stage)?;
        self.staged_data = true;
        self.outcome["payloadPath"] = json!(
            self.service
                .root
                .join(".lumen-deletion")
                .join(&self.stage_name)
                .join("data")
        );
        let (moved, _) = observed(&stage, OsStr::new("data"))?;
        let original = captured.tree[0].facts;
        if (moved.dev, moved.ino, moved.mode, moved.size, moved.mtime_ns)
            != (
                original.dev,
                original.ino,
                original.mode,
                original.size,
                original.mtime_ns,
            )
        {
            return Err("The staged Trash object changed".into());
        }
        Ok(moved)
    }
    fn stage_record(&mut self, stage: &File) -> JobResult<Facts> {
        let captured = self.captured;
        let (meta, _) = observed(self.info, OsStr::new(&captured.metadata))?;
        if meta != captured.metadata_facts {
            return Err("The recovery record changed before staging".into());
        }
        rename_exact(&captured.metadata, self.info, "record.trashinfo", &stage)?;
        self.staged_info = true;
        self.outcome["metadataPath"] = json!(
            self.service
                .root
                .join(".lumen-deletion")
                .join(&self.stage_name)
                .join("record.trashinfo")
        );
        let (moved_meta, _) = observed(&stage, OsStr::new("record.trashinfo"))?;
        let expected_meta = captured.metadata_facts;
        if (
            moved_meta.dev,
            moved_meta.ino,
            moved_meta.mode,
            moved_meta.size,
            moved_meta.mtime_ns,
        ) != (
            expected_meta.dev,
            expected_meta.ino,
            expected_meta.mode,
            expected_meta.size,
            expected_meta.mtime_ns,
        ) {
            return Err("The staged recovery record changed".into());
        }
        Ok(moved_meta)
    }
    fn delete_staged(&mut self, stage: File, moved: Facts, moved_meta: Facts) -> JobResult<()> {
        let Self {
            captured,
            token,
            index,
            service,
            deadline,
            ..
        } = *self;
        let mut manifest = captured.tree.clone();
        manifest
            .first_mut()
            .ok_or("Missing captured Trash item")?
            .facts = moved;
        self.outcome["state"] = json!("deleting");
        service.update_outcome(token, index, &self.outcome)?;
        delete_tree(
            &stage,
            &manifest,
            &service.stop,
            deadline,
            &mut self.outcome,
        )?;
        self.outcome["payloadPath"] = json!("");
        remove_at(&stage, "record.trashinfo", moved_meta, false)?;
        self.outcome["metadataPath"] = json!("");
        stage.sync_all().map_err(|error| error.to_string())?;
        drop(stage);
        Ok(())
    }
    pub(super) fn remove(&mut self) -> JobResult<()> {
        self.recheck()?;
        let Self {
            service,
            token,
            index,
            files,
            info,
            recovery,
            ..
        } = *self;
        let stage_name = self.stage_name.clone();
        mkdir_at(&recovery, &stage_name)?;
        let stage = directory(recovery.as_raw_fd(), OsStr::new(&stage_name), true)?;
        self.outcome["state"] = json!("staging");
        self.outcome["recoveryPath"] =
            json!(service.root.join(".lumen-deletion").join(&stage_name));
        service.update_outcome(token, index, &self.outcome)?;
        let moved = self.stage_payload(&stage)?;
        let moved_meta = self.stage_record(&stage)?;
        sync_stage(files, info, &stage)?;
        #[cfg(test)]
        if let Some(hook) = service
            .after_stage
            .lock()
            .map_err(|_| "Trash staging hook interrupted")?
            .as_ref()
        {
            hook()?;
        }
        self.delete_staged(stage, moved, moved_meta)?;
        let stage = name(OsStr::new(&stage_name))?;
        // SAFETY: The live recovery descriptor anchors the terminated stage name.
        if unsafe { libc::unlinkat(recovery.as_raw_fd(), stage.as_ptr(), libc::AT_REMOVEDIR) } != 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
        recovery.sync_all().map_err(|error| error.to_string())?;
        self.outcome["state"] = json!("deleted");
        self.outcome["recoveryPath"] = json!("");
        Ok(())
    }
}

fn sync_stage(files: &File, info: &File, stage: &File) -> JobResult<()> {
    files.sync_all().map_err(|error| error.to_string())?;
    info.sync_all().map_err(|error| error.to_string())?;
    stage.sync_all().map_err(|error| error.to_string())?;
    Ok(())
}
