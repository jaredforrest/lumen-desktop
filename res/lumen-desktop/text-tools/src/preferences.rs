use super::{
    OpenOptions, OpenOptionsExt, PathBuf, Result, Value, Write, env, fs, json, language,
    output, required,
};
pub(super) fn settings() -> Result<Value> {
    let bin = env::var("LUMEN_NIX_SETTINGS_BIN").unwrap_or_else(|_| "lumen-nix-settings".into());
    serde_json::from_str(&output(&bin, &["read"], 120)?).map_err(|e| e.to_string())
}
pub(super) fn set_section(section: &str, value: &Value) -> Result<Value> {
    let bin = env::var("LUMEN_NIX_SETTINGS_BIN").unwrap_or_else(|_| "lumen-nix-settings".into());
    serde_json::from_str(&output(&bin, &["set", section, &value.to_string()], 3600)?)
        .map_err(|e| e.to_string())
}
pub(super) fn state_path() -> Result<PathBuf> {
    let home = env::var_os("HOME").ok_or("HOME is missing")?;
    Ok(env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(home).join(".local/state"))
        .join("lumen-desktop/content/snippets.json"))
}
fn snippets(path: &std::path::Path, value: Option<&Value>) -> Result<Value> {
    fs::create_dir_all(path.parent().ok_or("Missing snippets directory")?)
        .map_err(|e| e.to_string())?;
    let lock_path = path.with_extension("lock");
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .mode(0o600)
        .open(lock_path)
        .map_err(|e| e.to_string())?;
    if lock.lock().is_err() {
        return Err("Snippet lock failed".into());
    }
    if let Some(value) = value {
        let temp = path.with_extension(format!("tmp-{}", std::process::id()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        file.write_all(value.to_string().as_bytes())
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(temp, path).map_err(|e| e.to_string())?;
    }
    let data = fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .unwrap_or_else(|| json!([]));
    Ok(if data.is_array() { data } else { json!([]) })
}
pub(super) fn options(action: &str, data: &Value) -> Result<Value> {
    let mut options = settings()?["textTools"].clone();
    if action == "automatic-replacements" {
        options["automaticReplacements"] =
            json!(data["enabled"].as_bool().ok_or("Missing enabled")?);
        options = set_section("textTools", &options)?["textTools"].clone();
    }
    if action == "language" {
        options["language"] = json!(language(data["value"].as_str())?);
        options = set_section("textTools", &options)?["textTools"].clone();
    }
    Ok(
        json!({"snippets":snippets(&state_path()?, None)?,"automaticReplacements":options["automaticReplacements"],
                "language":options["language"].as_str().unwrap_or("en_GB")}),
    )
}
pub(super) fn save(data: &Value, path: impl FnOnce() -> Result<PathBuf>) -> Result<Value> {
    let name = required(data, "name")?.trim();
    let content = required(data, "text")?;
    if name.is_empty()
        || name.chars().count() > 80
        || content.is_empty()
        || content.chars().count() > 8192
    {
        return Err("Provide a short name and 1–8,192 characters of replacement text".into());
    }
    let path = path()?;
    let mut rows = snippets(&path, None)?.as_array().cloned().unwrap_or_default();
    rows.retain(|row| row["name"] != name);
    rows.push(json!({"name":name,"text":content}));
    if rows.len() > 100 {
        return Err("Keep no more than 100 replacements".into());
    }
    Ok(json!({"snippets":snippets(&path, Some(&json!(rows)))?}))
}
pub(super) fn delete(data: &Value, path: impl FnOnce() -> Result<PathBuf>) -> Result<Value> {
    let path = path()?;
    let mut rows = snippets(&path, None)?.as_array().cloned().unwrap_or_default();
    rows.retain(|row| row["name"] != data["name"]);
    Ok(json!({"snippets":snippets(&path, Some(&json!(rows)))?}))
}
