use super::{Path, PathBuf, Result, Value, env, fs, running, update};
fn expanded(value: &str) -> PathBuf {
    if value == "~" {
        return env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(value));
    }
    if let Some(tail) = value.strip_prefix("~/") {
        return env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("~"))
            .join(tail);
    }
    PathBuf::from(value)
}

fn user_directory(config: &Path, args: &[String]) -> PathBuf {
    let mut root = config.join("BraveSoftware/Brave-Browser");
    for (index, arg) in args.iter().enumerate() {
        if let Some(value) = arg.strip_prefix("--user-data-dir=") {
            root = expanded(value);
        } else if arg == "--user-data-dir" {
            if let Some(value) = args.get(index + 1) {
                root = expanded(value);
            }
        }
    }
    root
}
pub(super) fn brave(config: &Path, args: &[String]) -> Result<()> {
    let root = user_directory(config, args);
    if running(&root) {
        return Ok(());
    }
    let mut profiles = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path().join("Preferences");
            if path.is_file() {
                profiles.push(path);
            }
        }
    }
    if profiles.is_empty() {
        profiles.push(root.join("Default/Preferences"));
    }
    let appearance: Value = serde_json::from_str(include_str!("../brave-appearance.json"))
        .map_err(|e| e.to_string())?;
    for profile in profiles {
        for (key, value) in appearance["profile"]
            .as_object()
            .ok_or("Invalid Brave appearance policy")?
        {
            update(&profile, key, value)?;
        }
    }
    for (key, value) in appearance["local_state"]
        .as_object()
        .ok_or("Invalid Brave state policy")?
    {
        update(&root.join("Local State"), key, value)?;
    }
    Ok(())
}
