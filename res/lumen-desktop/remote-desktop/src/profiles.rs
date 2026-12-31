use super::{Digest, HashMap, Path, PathBuf, SUPPORTED, Sha256, Value, fs, json};
fn roots() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    vec![
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"))
            .join("remmina"),
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join("remmina"),
    ]
}

fn profile(path: &Path) -> Result<Option<Value>, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let text = String::from_utf8(bytes).map_err(|error| error.to_string())?;

    let Some(keys) = profile_fields(&text)? else {
        return Ok(None);
    };
    let protocol = keys
        .get("protocol")
        .map(|value| value.to_ascii_uppercase())
        .unwrap_or_default();
    if !SUPPORTED.contains(&protocol.as_str()) {
        return Ok(None);
    }
    let identifier = format!("{:x}", Sha256::digest(path.as_os_str().as_encoded_bytes()));
    let server = keys.get("server").map(String::as_str).unwrap_or("");
    let host = if server.len() <= 253
        && !server.contains("://")
        && !server.contains('@')
        && server.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b':' | b'[' | b']' | b'-')
        }) {
        server
    } else {
        ""
    };
    let name = keys
        .get("name")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("Saved {protocol} connection"));
    let printer = keys
        .get("shareprinter")
        .is_some_and(|value| matches!(value.to_ascii_lowercase().as_str(), "1" | "true"));
    Ok(Some(
        json!({"id": &identifier[..24], "name": name.chars().take(160).collect::<String>(), "protocol":protocol,
                "host":host, "printer":printer}),
    ))
}

fn profile_fields(text: &str) -> Result<Option<HashMap<String, String>>, String> {
    let mut remmina = false;
    let mut keys: HashMap<String, String> = HashMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('#') || line.starts_with(';') || line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            remmina = &line[1..line.len() - 1] == "remmina";
            continue;
        }
        if !remmina {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err("Invalid Remmina profile".into());
        };
        let key = key.trim().to_ascii_lowercase();
        if keys.insert(key, value.trim().to_owned()).is_some() {
            return Err("Duplicate Remmina field".into());
        }
    }
    if !remmina && keys.is_empty() {
        return Ok(None);
    }
    Ok(Some(keys))
}
pub(super) fn profiles() -> (Vec<Value>, HashMap<String, PathBuf>) {
    let mut rows = Vec::new();
    let mut files = HashMap::new();
    for directory in roots() {
        let Ok(directory) = directory.canonicalize() else {
            continue;
        };
        if !directory.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "remmina")
            })
            .collect();
        paths.sort();
        for path in paths.into_iter().take(500) {
            let Ok(resolved) = path.canonicalize() else {
                continue;
            };
            if !resolved.starts_with(&directory)
                || !resolved.is_file()
                || fs::metadata(&resolved).map_or(true, |metadata| metadata.len() > 1024 * 1024)
            {
                continue;
            }
            let Ok(Some(row)) = profile(&resolved) else {
                continue;
            };
            let id = row["id"].as_str().unwrap_or("").to_owned();
            if files.insert(id.clone(), resolved).is_none() {
                rows.push(row);
            }
        }
    }
    rows.sort_by_key(|row| row["name"].as_str().unwrap_or("").to_lowercase());
    (rows, files)
}
