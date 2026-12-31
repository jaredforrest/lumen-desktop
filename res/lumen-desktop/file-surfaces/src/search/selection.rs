use super::{
    Command, Index, Path, PathBuf, PreviewSession, Result, Stdio, Value, env, fs, json,
    preview_token, skipped, uri,
};
impl Index {
    pub fn allowed(&self, path: &str) -> Result<PathBuf> {
        let path = Path::new(path);
        if !path.is_absolute()
            || fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink())
        {
            return Err("This file is no longer available".into());
        }
        let resolved = path
            .canonicalize()
            .map_err(|_| "This file is no longer available")?;
        let root = self
            .roots
            .iter()
            .find(|root| resolved.starts_with(root))
            .ok_or("This file is outside the search folders")?;
        if resolved
            .strip_prefix(root)
            .unwrap_or(Path::new(""))
            .components()
            .any(|part| skipped(&part.as_os_str().to_string_lossy()))
        {
            return Err("Hidden files are excluded from search".into());
        }
        Ok(resolved)
    }
    pub fn token(&self, path: &Path) -> Result<String> {
        let info =
            fs::symlink_metadata(path).map_err(|_| "The selected file is no longer available")?;
        preview_token(&self.source_generation, path, &info)
    }
    pub fn use_source_generation(&mut self, generation: String) {
        self.source_generation = generation;
    }
    pub fn selected(&self, path: &str, token: &str) -> Result<PathBuf> {
        let selected = self.allowed(path)?;
        if token.is_empty() || self.token(&selected)? != token {
            return Err("The selected file changed. Search again before opening it.".into());
        }
        Ok(selected)
    }
    pub fn preview(
        &self,
        session: &PreviewSession,
        request_id: u64,
        path: &str,
        token: &str,
    ) -> Result<Value> {
        let path = self.selected(path, token)?;
        let mut result = session
            .request(&path, 1, &Value::Null, Some(token), Some(request_id))
            .map_err(|e| e.to_string())?;
        if mime_guess::from_path(&path)
            .first_raw()
            .is_some_and(|mime| mime.starts_with("audio/") || mime.starts_with("video/"))
        {
            if let Some(map) = result.as_object_mut() {
                map.remove("uri");
            }
        }
        Ok(result)
    }
    pub fn open(&self, path: &str, token: &str, parent: bool) -> Result<Value> {
        let mut path = self.selected(path, token)?;
        if parent {
            path = path.parent().unwrap_or(&path).to_path_buf();
        }
        let mut args = vec!["8".to_owned()];
        if env::var("LUMEN_LAUNCH_SCOPES").as_deref() == Ok("1") {
            args.extend(["lumen-launch-app".into(), "--".into()]);
        }
        args.extend(["xdg-open".into(), uri(&path)]);
        let status = Command::new("timeout")
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("Application could not be opened".into());
        }
        Ok(json!({"opened":true}))
    }
}
