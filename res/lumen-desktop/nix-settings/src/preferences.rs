use super::{SettingsResult, Value, json};
pub(super) fn normalize_menu(mut value: Value) -> SettingsResult<Value> {
    let Some(object) = value.as_object_mut() else {
        return Ok(value);
    };
    if let Some(legacy) = object.remove("fullscreenVisibility") {
        if object.contains_key("visibility") {
            return Err(
                "Use only menuBar.visibility; remove the legacy fullscreenVisibility alias".into(),
            );
        }
        let visibility = match legacy.as_str() {
            Some("automatic") => "desktop",
            Some("always") => "always",
            _ => return Err("Invalid legacy menu visibility".into()),
        };
        object.insert("visibility".into(), json!(visibility));
    }
    Ok(value)
}

pub(super) fn normalize_settings(mut value: Value) -> SettingsResult<Value> {
    if let Some(menu) = value.get_mut("menuBar") {
        *menu = normalize_menu(menu.clone())?;
    }
    Ok(value)
}

pub(super) fn merge_section(current: &Value, patch: &Value) -> SettingsResult<Value> {
    let (Some(current), Some(patch)) = (current.as_object(), patch.as_object()) else {
        return Err("Preference patches must be objects".into());
    };
    let mut merged = current.clone();
    for (key, value) in patch {
        if !current.contains_key(key) {
            return Err("Unsupported preference key".into());
        }
        merged.insert(key.clone(), value.clone());
    }
    Ok(Value::Object(merged))
}

fn nix_string(value: &str) -> SettingsResult<String> {
    let encoded = serde_json::to_string(value).map_err(|error| error.to_string())?;
    if value
        .chars()
        .any(|c| (c as u32) < 32 && !matches!(c, '\n' | '\r' | '\t'))
    {
        let nested = serde_json::to_string(&encoded).map_err(|error| error.to_string())?;
        Ok(format!(
            "(builtins.fromJSON {})",
            nested.replace("${", "\\${")
        ))
    } else {
        Ok(encoded.replace("${", "\\${"))
    }
}

fn encode_object(
    entries: &serde_json::Map<String, Value>,
    depth: usize,
    column: usize,
) -> SettingsResult<String> {
    if entries.is_empty() {
        return Ok("{ }".into());
    }
    let indent = "  ".repeat(depth + 1);
    let mut rows = Vec::new();
    for (key, item) in entries {
        let prefix = format!("{} = ", nix_string(key)?);
        let value = encode(item, depth + 1, indent.len() + prefix.len())?;
        rows.push(format!("{prefix}{value};"));
    }
    // Keep short records together. Leave the outer settings sections on separate lines.
    let width = column + rows.iter().map(String::len).sum::<usize>() + rows.len() + 4;
    if depth > 0 && width <= 100 && !rows.iter().any(|row| row.contains('\n')) {
        return Ok(format!("{{ {} }}", rows.join(" ")));
    }
    let body = rows.join(&format!("\n{indent}"));
    Ok(format!("{{\n{indent}{body}\n{}}}", "  ".repeat(depth)))
}

fn encode(value: &Value, depth: usize, column: usize) -> SettingsResult<String> {
    match value {
        Value::Object(entries) => encode_object(entries, depth, column),
        Value::Array(items) => Ok(format!(
            "[ {} ]",
            items
                .iter()
                .map(|item| encode(item, depth + 1, 0))
                .collect::<SettingsResult<Vec<_>>>()?
                .join(" ")
        )),
        Value::String(value) => nix_string(value),
        _ => serde_json::to_string(value).map_err(|error| error.to_string()),
    }
}

pub(super) fn serialize(values: &Value) -> SettingsResult<String> {
    Ok(format!(
        "# Authoritative desktop settings. Edited by the Settings interface.\n# Never put secrets here: Nix build \
            outputs are publicly readable.\n{}\n",
        encode(values, 0, 0)?
    ))
}
