use super::{HashMap, Path, Result, Value, fs, json};
pub(super) fn parse_ini(input: &str) -> HashMap<String, HashMap<String, String>> {
    let mut sections = HashMap::<String, HashMap<String, String>>::new();
    let mut current = String::new();
    for line in input.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            current = name.to_string();
            sections.entry(current.clone()).or_default();
        } else if let Some((key, value)) = line.split_once('=') {
            sections
                .entry(current.clone())
                .or_default()
                .insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    sections
}

const INVALID_DISCOVERY: &str = "Automatic discovery requires the original read-only iCloud mirror configuration. \
        Custom storage settings need manual discovery.";

pub(super) fn validate_local_discovery(config: &Path) -> Result<()> {
    let content = fs::read_to_string(config).map_err(|_| INVALID_DISCOVERY)?;
    let sections = parse_ini(&content);
    let pairs: Vec<_> = sections
        .keys()
        .filter(|s| s.starts_with("pair "))
        .map(String::as_str)
        .collect();
    if pairs.len() != 2
        || !pairs.contains(&"pair icloud_calendar")
        || !pairs.contains(&"pair icloud_contacts")
    {
        return Err(INVALID_DISCOVERY.into());
    }
    let root = config.parent().and_then(Path::parent).ok_or(INVALID_DISCOVERY)?;
    for (kind, storage, url, target) in [
        (
            "calendar",
            "caldav",
            "https://caldav.icloud.com/",
            root.join("icloud"),
        ),
        (
            "contacts",
            "carddav",
            "https://contacts.icloud.com/",
            root.parent().ok_or(INVALID_DISCOVERY)?.join("contacts/icloud"),
        ),
    ] {
        validate_pair(&sections, kind, storage, url, &target)?;
    }
    Ok(())
}
fn validate_pair(
    sections: &HashMap<String, HashMap<String, String>>,
    kind: &str,
    storage: &str,
    url: &str,
    target: &Path,
) -> Result<()> {
    let pair = sections
        .get(&format!("pair icloud_{kind}"))
        .ok_or(INVALID_DISCOVERY)?;
    let local = sections
        .get(&format!("storage icloud_{kind}_local"))
        .ok_or(INVALID_DISCOVERY)?;
    let remote = sections
        .get(&format!("storage icloud_{kind}_remote"))
        .ok_or(INVALID_DISCOVERY)?;
    let equal = |map: &HashMap<String, String>, key: &str, expected: Value| -> bool {
        map.get(key)
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            == Some(expected)
    };
    if !equal(pair, "a", json!(format!("icloud_{kind}_local")))
        || !equal(pair, "b", json!(format!("icloud_{kind}_remote")))
        || !equal(pair, "collections", json!(["from b"]))
        || !equal(pair, "conflict_resolution", json!("b wins"))
        || !equal(local, "type", json!("filesystem"))
        || !equal(local, "path", json!(target.to_string_lossy().to_string()))
        || !equal(remote, "type", json!(storage))
        || !equal(remote, "url", json!(url))
        || !equal(remote, "read_only", json!(true))
        || target.is_symlink()
    {
        return Err(INVALID_DISCOVERY.into());
    }
    Ok(())
}
