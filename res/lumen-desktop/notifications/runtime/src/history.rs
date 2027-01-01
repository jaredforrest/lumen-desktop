use super::{
    HashSet, History, LIMIT, Path, PermissionsExt, Result, Row, Value, fs, json, local_image,
    notification_app, notification_icon, notification_summary, timestamp_ns,
};
use crate::unicode::sanitize_lone_surrogates;
fn bounded_text(value: &Value, key: &str, limit: usize) -> Result<String> {
    let text = value[key].as_str().ok_or("Invalid notification text")?;
    if text.chars().count() > limit || text.contains('\u{FDD0}') {
        return Err("Invalid notification text".into());
    }
    Ok(text.to_owned())
}
pub fn restored_row(value: &Value) -> Result<Row> {
    let app = bounded_text(value, "app", 256)?;
    let desktop = bounded_text(value, "desktop", 256)?;
    let summary = bounded_text(value, "summary", 1024)?;
    let body = bounded_text(value, "body", 8192)?;
    let icon = bounded_text(value, "icon", 16384)?;
    let image = bounded_text(value, "image", 16384)?;
    let id = value["id"]
        .as_u64()
        .filter(|v| *v > 0 && *v <= u32::MAX as u64)
        .ok_or("Invalid notification number")? as u32;
    let timestamp = value["timestamp"]
        .as_i64()
        .filter(|v| *v >= 0 && *v <= 8_640_000_000_000_000)
        .ok_or("Invalid notification number")?;
    let urgency = value["urgency"]
        .as_u64()
        .filter(|v| *v <= 2)
        .ok_or("Invalid notification number")? as u8;
    let resident = value["resident"]
        .as_bool()
        .ok_or("Invalid notification flag")?;
    let transient = value["transient"]
        .as_bool()
        .ok_or("Invalid notification flag")?;
    let unread = value["unread"]
        .as_bool()
        .ok_or("Invalid notification flag")?;
    if transient {
        return Err("Transient notifications are not history".into());
    }
    Ok(Row {
        id,
        app: notification_app(&app, &desktop),
        desktop,
        summary: notification_summary(&summary),
        body,
        icon: notification_icon(&icon),
        image: local_image(&image),
        actions: Vec::new(),
        urgency,
        resident,
        transient,
        timestamp,
        active: false,
        sender: String::new(),
        unread,
        banner: false,
        delivery: String::new(),
        deadline: 0.,
        banner_deadline: 0.,
        held: None,
        held_by: None,
    })
}
pub fn restore_history(file: &Path, initial_dnd: bool) -> Result<History> {
    let mut history = History {
        rows: Vec::new(),
        dnd: initial_dnd,
        next_id: 1,
    };
    let raw = match fs::read(file) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(history),
        Err(e) => return Err(e.to_string()),
    };
    let (safe, mut invalid) = sanitize_lone_surrogates(&raw);
    let state = match serde_json::from_slice::<Value>(&safe) {
        Ok(state) if state.is_object() => state,
        _ => {
            invalid = true;
            json!({})
        }
    };
    invalid |= restore_values(&state, &mut history);
    if invalid {
        quarantine(file)?;
    }
    Ok(history)
}
fn restore_values(state: &Value, history: &mut History) -> bool {
    let mut invalid = false;
    if let Some(dnd) = state.get("dnd") {
        if let Some(value) = dnd.as_bool() {
            history.dnd = value;
        } else {
            invalid = true;
        }
    }
    if let Some(next) = state.get("nextId") {
        if let Some(value) = next.as_u64().filter(|v| *v > 0 && *v <= u32::MAX as u64) {
            history.next_id = value as u32;
        } else {
            invalid = true;
        }
    }
    let rows = match state.get("rows") {
        Some(Value::Array(rows)) => rows.clone(),
        None => Vec::new(),
        _ => {
            invalid = true;
            Vec::new()
        }
    };
    let mut seen = HashSet::new();
    for value in rows {
        if history.rows.len() >= LIMIT {
            break;
        }
        match restored_row(&value) {
            Ok(row) if seen.insert(row.id) => history.rows.push(row),
            _ => invalid = true,
        }
    }
    invalid
}
fn quarantine(file: &Path) -> Result<()> {
    let backup = file.with_file_name(format!("history-invalid-{}.json", timestamp_ns()?));
    let images = fs::read_dir(file.parent().ok_or("Invalid history path")?)
        .map_err(|e| e.to_string())?
        .filter_map(|item| item.ok().map(|item| item.path()))
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("image-"))
                && path.extension().is_some_and(|ext| ext == "png")
                && fs::symlink_metadata(path)
                    .is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
        })
        .collect::<Vec<_>>();
    if !images.is_empty() {
        let dir = backup.with_extension("images");
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        for image in images {
            let copied = dir.join(image.file_name().ok_or("Invalid notification image path")?);
            fs::copy(&image, &copied).map_err(|e| e.to_string())?;
            fs::set_permissions(copied, fs::Permissions::from_mode(0o600))
                .map_err(|e| e.to_string())?;
        }
    }
    fs::rename(file, &backup).map_err(|e| e.to_string())?;
    fs::set_permissions(&backup, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    eprintln!(
        "Recovered notification history; original saved to {}",
        backup.display()
    );
    Ok(())
}
