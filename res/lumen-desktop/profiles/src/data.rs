use super::{
    BTreeSet, DirBuilderExt, Map, OpenOptions, OpenOptionsExt, Path, ProfileResult, SystemTime,
    UNIX_EPOCH, Value, Write, fs, json,
};
pub(super) fn object(value: &Value) -> ProfileResult<&Map<String, Value>> {
    value
        .as_object()
        .ok_or("Native profile must be a JSON object".into())
}

pub(super) fn atomic(path: &Path, value: &Value) -> ProfileResult<()> {
    let parent = path.parent().ok_or("File has no parent")?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)
        .map_err(|error| error.to_string())?;
    let name = format!(
        ".profile-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_nanos()
    );
    let temporary = parent.join(name);
    let result = (|| {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        serde_json::to_writer(&mut file, value).map_err(|error| error.to_string())?;
        file.flush().map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        fs::rename(&temporary, path).map_err(|error| error.to_string())
    })();
    if temporary.exists() {
        let _ = fs::remove_file(temporary);
    }
    result
}

pub(super) fn load(path: &Path) -> ProfileResult<Value> {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
        Err(error) => return Err(error.to_string()),
    };
    let value: Value = serde_json::from_slice(&data).map_err(|error| error.to_string())?;
    object(&value)?;
    Ok(value)
}

pub(super) fn merge(values: &[&Value]) -> ProfileResult<Value> {
    let mut result = Map::new();
    for value in values {
        for (key, item) in object(value)? {
            if item.is_object() && result.get(key).is_some_and(Value::is_object) {
                result.insert(key.clone(), merge(&[&result[key], item])?);
            } else {
                result.insert(key.clone(), item.clone());
            }
        }
    }
    Ok(Value::Object(result))
}

fn check_fields(
    value: &Map<String, Value>,
    policy: &Map<String, Value>,
    fields: &Map<String, Value>,
    prefix: &str,
) -> ProfileResult<()> {
    let unknown: BTreeSet<String> = value
        .keys()
        .filter(|key| !policy.contains_key(*key) && !fields.contains_key(*key))
        .map(|key| format!("{prefix}{key}"))
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "Unclassified native profile fields: {}",
            unknown.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(())
}
pub(super) fn partition(
    value: &Value,
    policy: &Value,
    fields: &Value,
    prefix: &str,
) -> ProfileResult<(Value, Value)> {
    let value = object(value)?;
    let policy = object(policy)?;
    let fields = object(fields)?;
    check_fields(value, policy, fields, prefix)?;
    let mut proposed = Map::new();
    let mut state = Map::new();
    for (key, default) in policy {
        let item = value.get(key).unwrap_or(default);
        if default.is_object() {
            if !item.is_object() {
                return Err(format!("Invalid native object: {prefix}{key}"));
            }
            let empty = json!({});
            let (preference, retained) = partition(
                item,
                default,
                fields.get(key).unwrap_or(&empty),
                &format!("{prefix}{key}."),
            )?;
            proposed.insert(key.clone(), preference);
            if retained
                .as_object()
                .is_some_and(|object| !object.is_empty())
            {
                state.insert(key.clone(), retained);
            }
        } else {
            proposed.insert(key.clone(), item.clone());
        }
    }
    for (key, default) in fields {
        if policy.contains_key(key) {
            continue;
        }
        let Some(item) = value.get(key) else {
            continue;
        };
        if default.is_object() {
            if !item.is_object() {
                return Err(format!("Invalid state object: {prefix}{key}"));
            }
            let (_, retained) = partition(item, &json!({}), default, &format!("{prefix}{key}."))?;
            state.insert(key.clone(), retained);
        } else {
            state.insert(key.clone(), item.clone());
        }
    }
    Ok((Value::Object(proposed), Value::Object(state)))
}
