use super::{
    DirBuilderExt, Map, OpenOptions, OpenOptionsExt, Path, ProfileResult, SystemTime, UNIX_EPOCH,
    Value, Write, fs, json, object,
};
pub(super) fn ini_read(path: &Path) -> ProfileResult<Value> {
    if !path.exists() {
        return Ok(json!({}));
    }
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let mut section = String::new();
    let mut sections = Vec::new();
    let mut fields = Map::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(['#', ';']) {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = trimmed[1..trimmed.len() - 1].to_owned();
            sections.push(section.clone());
            continue;
        }
        if section == "General" {
            let (key, value) = trimmed
                .split_once(['=', ':'])
                .ok_or("Invalid Prism INI entry")?;
            let key = key.trim();
            if fields.contains_key(key) {
                return Err("Duplicate Prism INI field".into());
            }
            fields.insert(key.to_owned(), Value::String(value.trim().to_owned()));
        }
    }
    if sections != ["General"] {
        return Err("Unclassified Prism INI section".into());
    }
    Ok(Value::Object(fields))
}

pub(super) fn ini_write(path: &Path, value: &Value) -> ProfileResult<()> {
    let parent = path.parent().ok_or("Prism file has no parent")?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)
        .map_err(|error| error.to_string())?;
    let temporary = parent.join(format!(
        ".prism-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_nanos()
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        file.write_all(b"[General]\n")
            .map_err(|error| error.to_string())?;
        for (key, item) in object(value)? {
            let item = item.as_str().ok_or("Prism value must be a string")?;
            if key.contains(['\n', '\r', '=', ':']) || item.contains(['\n', '\r']) {
                return Err("Invalid Prism INI value".into());
            }
            writeln!(file, "{key} = {item}").map_err(|error| error.to_string())?;
        }
        file.sync_all().map_err(|error| error.to_string())?;
        fs::rename(&temporary, path).map_err(|error| error.to_string())
    })();
    if temporary.exists() {
        let _ = fs::remove_file(temporary);
    }
    result
}
