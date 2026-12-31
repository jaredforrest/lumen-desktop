use super::{
    Facts, LIMIT, MetadataExt, Path, PathBuf, TAG_IDS, Value,
    fold, fs, json, kind, uri,
};
fn terms(raw_query: &str) -> Result<(String, Vec<&str>), String> {
    let tag_terms: Vec<&str> = raw_query
        .split_whitespace()
        .filter_map(|part| part.strip_prefix("tag:"))
        .collect();
    if tag_terms.iter().any(|tag| !TAG_IDS.contains(tag)) {
        return Err(
            "Unknown colour tag; use red, orange, yellow, green, blue, purple or grey".into(),
        );
    }
    let query = raw_query
        .split_whitespace()
        .filter(|part| !part.starts_with("tag:"))
        .collect::<Vec<_>>()
        .join(" ");
    Ok((query, tag_terms))
}
pub(super) fn scan(
    folder: &Path,
    scan_folder: &Path,
    data: &Value,
    inspect: &impl Fn(&Value) -> Result<Value, String>,
) -> Result<(Vec<Value>, bool, u32), String> {
    let raw_query = fold(data["query"].as_str().unwrap_or(""));
    let (query, tag_terms) = terms(&raw_query)?;
    let mut rows = Vec::new();
    let mut unreadable = 0;
    let mut scanned = 0;
    let mut limited = false;
    let entries = fs::read_dir(&scan_folder).map_err(|error| error.to_string())?;
    for item in entries {
        scanned += 1;
        if scanned > 100_000 {
            limited = true;
            break;
        }
        let Ok(item) = item else {
            unreadable += 1;
            continue;
        };
        let name = item.file_name().to_string_lossy().to_string();
        if data["hidden"] != true && name.starts_with('.') {
            continue;
        }
        if !query.is_empty() && !fold(&name).contains(&query) {
            continue;
        }
        let inspection_path = item.path();
        let path = folder.join(&name);
        let info = match fs::symlink_metadata(&inspection_path) {
            Ok(info) => info,
            Err(_) => {
                unreadable += 1;
                continue;
            }
        };
        let Some(row) = inspect_row(&inspection_path, path, name, info, &tag_terms, inspect)?
        else {
            continue;
        };
        rows.push(row);
        if rows.len() >= LIMIT {
            limited = true;
            break;
        }
    }
    Ok((rows, limited, unreadable))
}
fn inspect_row(
    inspection_path: &Path,
    path: PathBuf,
    name: String,
    info: fs::Metadata,
    tag_terms: &[&str],
    inspect: &impl Fn(&Value) -> Result<Value, String>,
) -> Result<Option<Value>, String> {
    let facts = Facts::read(&inspection_path).map_err(|error| error.to_string())?;
    let metadata = inspect(
        &json!({"action":"inspect","path":inspection_path,"mode":info.mode(),"device":info.dev(),"inode":info.ino(),
                "nlink":info.nlink()}),
    )?;
    let state = &metadata["linkState"];
    let directory = state["directory"] == true;
    let tags = metadata["tags"].as_array().cloned().unwrap_or_default();
    if tag_terms
        .iter()
        .any(|tag| !tags.iter().any(|item| item["id"].as_str() == Some(*tag)))
    {
        return Ok(None);
    }
    let file_kind = kind(&name, directory);
    Ok(Some(json!({
        "actionFacts":facts.wire(),"identity":metadata["identity"],"renameFollow":metadata["renameFollow"],
        "tags":tags,"tagsSupported":metadata["supported"],"tagsError":metadata["error"],
        "name":name,"path":path,"uri":uri(&path),"directory":directory,
        "link":state["link"],"linkStatus":state["linkStatus"],"linkError":state["linkError"],
        "size":info.len(),"mtime":info.mtime() as f64 + info.mtime_nsec() as f64 / 1e9,"kind":file_kind,
    })))
}
