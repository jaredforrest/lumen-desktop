use super::{
    MetadataExt, OpenOptions, OpenOptionsExt, Path, PermissionsExt, Read, Value, Write,
    fs, json,
};
/// Strict persistent Files preferences, serialized with a per-file lock.
pub fn preferences(data: &Value, state_root: &Path) -> Result<Value, String> {
    let file = state_root.join("lumen-desktop/session/files.json");
    let parent = file.parent().ok_or("Invalid preference path")?;
    let _lock = lock(parent, &file)?;
    let mut prefs = load(&file);
    if data["action"] == "save-preferences" {
        let incoming = data["preferences"]
            .as_object()
            .ok_or("Unknown file preference")?;
        for (key, value) in incoming {
            validate(key, value)?;
        }
        for (key, value) in incoming {
            prefs[key] = value.clone();
        }
        let mut temp =
            tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
        serde_json::to_writer(&mut temp, &prefs).map_err(|error| error.to_string())?;
        temp.flush()
            .and_then(|_| temp.as_file().sync_all())
            .map_err(|error| error.to_string())?;
        temp.persist(&file).map_err(|error| error.to_string())?;
    }
    Ok(json!({"preferences":prefs}))
}
fn lock(parent: &Path, file: &Path) -> Result<fs::File, String> {
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let parent_info = fs::symlink_metadata(parent).map_err(|error| error.to_string())?;
    if !parent_info.is_dir()
        || parent_info.file_type().is_symlink()
        // SAFETY: geteuid reads effective credentials without taking pointers or changing them..
        || parent_info.uid() != unsafe { libc::geteuid() }
    {
        return Err("Files preference directory is unavailable".into());
    }
    fs::set_permissions(parent, fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .mode(0o600)
        .open(file.with_extension("lock"))
        .map_err(|error| error.to_string())?;
    if lock.lock().is_err() {
        return Err("Files preferences are busy".into());
    }
    Ok(lock)
}
fn load(file: &Path) -> Value {
    let mut bytes = Vec::new();
    if OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&file)
        .and_then(|reader| reader.take(1_048_577).read_to_end(&mut bytes).map(|_| ()))
        .is_ok()
        && bytes.len() <= 1_048_576
    {
        serde_json::from_slice::<Value>(&bytes)
            .ok()
            .filter(Value::is_object)
            .unwrap_or(json!({}))
    } else {
        json!({})
    }
}
fn validate(key: &str, value: &Value) -> Result<(), String> {
    let valid = match key {
        "view" => ["grid", "list", "columns", "gallery"].contains(&value.as_str().unwrap_or("")),
        "sort" => ["name", "modified", "size", "kind"].contains(&value.as_str().unwrap_or("")),
        "descending" | "hidden" | "foldersFirst" => value.is_boolean(),
        "groupBy" => ["none", "kind"].contains(&value.as_str().unwrap_or("")),
        "sidebarWidth" => value
            .as_i64()
            .is_some_and(|number| (120..=360).contains(&number)),
        "previewWidth" => value
            .as_i64()
            .is_some_and(|number| (160..=600).contains(&number)),
        "columnWidths" => valid_widths(value),
        "collapsedSidebarGroups" => valid_groups(value),
        "favorites" => valid_favorites(value),
        _ => return Err("Unknown file preference".into()),
    };
    if !valid {
        return Err(format!("Invalid file preference: {key}"));
    }
    Ok(())
}
fn valid_widths(value: &Value) -> bool {
    value.as_array().is_some_and(|widths| {
        widths.len() <= 16
            && widths.iter().all(|width| {
                width
                    .as_i64()
                    .is_some_and(|number| (160..=600).contains(&number))
            })
    })
}
fn valid_groups(value: &Value) -> bool {
    value.as_array().is_some_and(|groups| {
        groups
            .iter()
            .all(|group| ["favourites", "locations"].contains(&group.as_str().unwrap_or("")))
            && groups.len()
                == groups
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len()
    })
}
fn valid_favorites(value: &Value) -> bool {
    value.is_null()
        || value.as_array().is_some_and(|items| {
            items.len() <= 32
                && items.iter().all(valid_favorite)
                && items
                    .iter()
                    .map(|item| item["path"].as_str())
                    .collect::<std::collections::HashSet<_>>()
                    .len()
                    == items.len()
        })
}
fn valid_favorite(value: &Value) -> bool {
    let Some(item) = value.as_object() else {
        return false;
    };
    if item.len() != 2 || !item.contains_key("name") || !item.contains_key("path") {
        return false;
    }
    let Some(name) = item["name"].as_str() else {
        return false;
    };
    let Some(path) = item["path"].as_str() else {
        return false;
    };
    !name.trim().is_empty()
        && name.chars().count() <= 64
        && !name.chars().any(char::is_control)
        && path.starts_with('/')
        && path.chars().count() <= 4096
        && !path.chars().any(char::is_control)
}
