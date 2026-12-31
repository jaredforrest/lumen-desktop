use super::{
    CString, MetadataExt, OsStrExt, Path, PathBuf, Service, Value, env, files, fs, io, json,
    required, symlink,
};
impl Service {
    pub(super) fn local_action(&self, request: &Value, action: &str) -> Result<Value, String> {
        let path = files::local_path(required(request, "path")?)?;
        match action {
            "set-tags" => {
                self.tags.lock().unwrap().tag(&json!({"action":"write","path":path,"tags":request["tags"],
                            "identity":request["identity"]}))?;
                Ok(json!({"ok":true,"selected":path}))
            }
            "info" => self.info(&path),
            "make-link" => Self::make_link(&path),
            "open" => self.open(&path),
            "mkdir" => Self::mkdir(&path, request),
            "rename" => Self::rename(&path, request),
            "copy" | "move" => self.transfer(&path, request, action),
            "trash" => {
                if path == path.parent().unwrap_or(&path)
                    || path == PathBuf::from(env::var_os("HOME").unwrap_or_default())
                {
                    return Err("This location cannot be moved to Trash".into());
                }
                self.run_job("trash", &path, None)?;
                Ok(json!({"ok":true}))
            }
            _ => Err("Unsupported Files action".into()),
        }
    }
    fn make_link(path: &Path) -> Result<Value, String> {
        fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        for index in 1..=10_001 {
            let name = format!(
                "{} link{}",
                path.file_name().unwrap_or_default().to_string_lossy(),
                if index == 1 {
                    String::new()
                } else {
                    format!(" {index}")
                }
            );
            let target = path.with_file_name(name);
            match symlink(&path, &target) {
                Ok(()) => return Ok(json!({"ok":true,"selected":target})),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.to_string()),
            }
        }
        Err("No available link name".into())
    }
    fn open(&self, path: &Path) -> Result<Value, String> {
        let info = fs::symlink_metadata(&path).map_err(|_| "This item is no longer available")?;
        let state = self
            .tags
            .lock()
            .unwrap()
            .tag(&json!({"action":"describe-link","path":path,"mode":info.mode()}))?;
        if state["linkStatus"] == "broken" {
            return Err(state["linkError"]
                .as_str()
                .unwrap_or("This item is no longer available")
                .into());
        }
        if state["linkStatus"] == "permission-denied" {
            return Err(state["linkError"]
                .as_str()
                .unwrap_or("Permission denied")
                .into());
        }
        if let Some(error) = state["linkError"]
            .as_str()
            .filter(|error| !error.is_empty())
        {
            return Err(error.into());
        }
        if !path.exists() {
            return Err("This item is no longer available".into());
        }
        self.run_open(&path)?;
        Ok(json!({"ok":true}))
    }
    fn rename(path: &Path, request: &Value) -> Result<Value, String> {
        let target = path.with_file_name(files::local_name(required(request, "name")?)?);
        if target != path {
            let from =
                CString::new(path.as_os_str().as_bytes()).map_err(|_| "Invalid source path")?;
            let to =
                CString::new(target.as_os_str().as_bytes()).map_err(|_| "Invalid target path")?;
            // SAFETY: both C strings remain alive for the entire renameat2 call.
            if unsafe {
                libc::renameat2(
                    libc::AT_FDCWD,
                    from.as_ptr(),
                    libc::AT_FDCWD,
                    to.as_ptr(),
                    libc::RENAME_NOREPLACE,
                )
            } != 0
            {
                return Err(io::Error::last_os_error().to_string());
            }
        }
        Ok(json!({"ok":true,"selected":target}))
    }
    fn transfer(&self, path: &Path, request: &Value, action: &str) -> Result<Value, String> {
        let folder = files::local_path(required(request, "destination")?)?;
        if !folder.is_dir() {
            return Err("The destination is not a folder".into());
        }
        let target = folder.join(path.file_name().ok_or("Invalid source name")?);
        Self::check_transfer(path, &folder, &target)?;
        self.run_job(action, &path, Some(&folder))?;
        Ok(json!({"ok":true,"selected":target}))
    }
    fn mkdir(path: &Path, request: &Value) -> Result<Value, String> {
        let target = path.join(files::local_name(required(request, "name")?)?);
        fs::create_dir(&target).map_err(|error| error.to_string())?;
        Ok(json!({"ok":true,"selected":target}))
    }
    fn check_transfer(path: &Path, folder: &Path, target: &Path) -> Result<(), String> {
        let resolved_source = fs::canonicalize(&path).map_err(|error| error.to_string())?;
        let resolved_target = fs::canonicalize(&folder)
            .map_err(|error| error.to_string())?
            .join(path.file_name().ok_or("Invalid source name")?);
        if target == path
            || resolved_target == resolved_source
            || (target.exists() && fs::canonicalize(&target).ok() == Some(resolved_source.clone()))
        {
            return Err("Choose a different destination folder".into());
        }
        if path.is_dir()
            && !fs::symlink_metadata(&path)
                .map_err(|error| error.to_string())?
                .file_type()
                .is_symlink()
            && resolved_target.starts_with(&resolved_source)
        {
            return Err("A folder cannot be placed inside itself".into());
        }
        if fs::symlink_metadata(&target).is_ok() {
            return Err("An item with this name already exists; nothing was replaced".into());
        }
        Ok(())
    }
}
