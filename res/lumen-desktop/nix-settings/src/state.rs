use super::{
    DirBuilderExt, File, OpenOptions, OpenOptionsExt, Path, PathBuf, SettingsResult, Value,
    activate, build, env, fs, git, json, json_file, lock, normalize_settings, required_env,
    runtime,
};
pub(super) fn sync() -> SettingsResult<Value> {
    if env::var_os("LUMEN_NIX_SETTINGS_DEPLOY").is_some_and(|value| !value.is_empty()) {
        return read_settings();
    }
    let _guard = lock()?;
    if let Some(active) = env::var("LUMEN_NIX_SETTINGS_ACTIVE")
        .ok()
        .filter(|value| !value.is_empty())
    {
        if let Some(desired) = desired_settings() {
            return Ok(desired);
        }
        return normalize_settings(json_file(Path::new(&active))?);
    }
    let bundle = build(Path::new(&required_env("LUMEN_NIX_SETTINGS_SOURCE")?))?;
    activate(&bundle)?;
    normalize_settings(json_file(&bundle.join("settings.json"))?)
}

pub(super) fn asynchronous() -> bool {
    env::var("LUMEN_NIX_SETTINGS_ASYNC").as_deref() == Ok("1")
}
fn desired_path() -> SettingsResult<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .ok_or("No settings state directory")?;
    Ok(base.join("lumen-desktop/settings/current.json"))
}
fn desired_settings() -> Option<Value> {
    if !asynchronous() {
        return None;
    }
    let source = env::var("LUMEN_NIX_SETTINGS_SOURCE").ok()?;
    let saved = json_file(&desired_path().ok()?).ok()?;
    if saved["sourcePath"].as_str() != Some(&source)
        || saved["source"].as_str() != Some(&fs::read_to_string(&source).ok()?)
    {
        return None;
    }
    let repo = env::var("LUMEN_NIX_SETTINGS_BUILD_SOURCE").ok()?;
    if saved["revision"].as_str()
        != Some(git(Path::new(&repo), &["rev-parse", "HEAD"]).ok()?.as_str())
    {
        return None;
    }
    normalize_settings(saved["settings"].clone()).ok()
}
pub(super) fn save_desired(source: &Path, values: &Value, revision: &str) -> SettingsResult<()> {
    let path = desired_path()?;
    let parent = path.parent().ok_or("No settings state parent")?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)
        .map_err(|error| error.to_string())?;
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        serde_json::to_writer(&mut file,&json!({"revision":revision,"sourcePath":source,
                    "source":fs::read_to_string(source).map_err(|error|error.to_string())?,"settings":values})).map_err(
            |error|error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        fs::rename(&temporary, &path).map_err(|error| error.to_string())?;
        File::open(parent)
            .and_then(|file| file.sync_all())
            .map_err(|error| error.to_string())
    })();
    let _ = fs::remove_file(temporary);
    result
}

pub(super) fn read_settings() -> SettingsResult<Value> {
    if let Some(desired) = desired_settings() {
        return Ok(desired);
    }
    if let Some(active) = env::var("LUMEN_NIX_SETTINGS_ACTIVE")
        .ok()
        .filter(|value| !value.is_empty())
    {
        return normalize_settings(json_file(Path::new(&active))?);
    }
    let installed = Path::new("/etc/nix/desktop-settings.json");
    if installed.exists() {
        return normalize_settings(json_file(installed)?);
    }
    let file = runtime()?.join("current/settings.json");
    if !file.exists() {
        sync()?;
    }
    normalize_settings(json_file(&file)?)
}
