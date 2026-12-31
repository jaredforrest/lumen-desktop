use super::{
    OpenOptionsExt, PathBuf, PermissionsExt, Result, SystemTime, UNIX_EPOCH, Value, Write, env, fs,
    json, unlocked,
};
pub(super) fn directory() -> Result<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .ok_or("Home directory is unavailable")?;
    let path = base.join("lumen-wifi-vault");
    fs::create_dir_all(&path).map_err(|_| "Unable to save Wi-Fi sync status")?;
    if fs::symlink_metadata(&path)
        .map_err(|_| "Wi-Fi sync status is unavailable")?
        .file_type()
        .is_symlink()
    {
        return Err("Wi-Fi sync status directory redirects elsewhere".into());
    }
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
        .map_err(|_| "Unable to protect Wi-Fi sync status")?;
    Ok(path)
}
pub(super) fn report(state: &str, message: &str, added: usize, updated: usize) -> Result<Value> {
    let value = json!({"state":state,"message":message,"uploaded":added,"cached":updated,
            "checkedAt":SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()});
    let path = directory()?.join("status.json");
    let next = path.with_extension("new");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&next)
        .map_err(|_| "Unable to save Wi-Fi sync status")?;
    file.write_all(value.to_string().as_bytes())
        .map_err(|_| "Unable to save Wi-Fi sync status")?;
    fs::rename(next, path).map_err(|_| "Unable to save Wi-Fi sync status")?;
    Ok(value)
}
pub fn status() -> Value {
    if !directory().is_ok_and(|p| p.join("enabled").exists()) {
        return json!({"state":"disabled","message":"Keep Wi-Fi passwords in Bitwarden, with an offline cache"});
    }
    if !unlocked() {
        return json!({"state":"locked","message":"Unlock Bitwarden to sync. Saved Wi-Fi works offline."});
    }
    directory()
        .ok()
        .and_then(|p| fs::read(p.join("status.json")).ok())
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or(json!({"state":"ready","message":"Ready to sync Wi-Fi passwords"}))
}
