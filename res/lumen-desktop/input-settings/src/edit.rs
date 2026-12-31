use super::{
    AsRawFd, Field, Map, OpenOptions, OpenOptionsExt, Result, Value, apply_value,
    confirmed, current_value, devices, exact_device, field, json, object, rows, runtime, save,
    saved, snapshot, valid, values,
};
pub(super) fn handle(request: &Value) -> Result<Value> {
    if !request.is_object() {
        return Err("Expected an input settings request".into());
    }
    let action = request["action"].as_str().unwrap_or("status");
    if action == "status" {
        return snapshot();
    }
    let folder = runtime()?.join("lumen-input-settings");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let lock = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(folder.join("edit.lock"))
        .map_err(|e| e.to_string())?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let saved = saved()?;
    let connected = devices()?;
    let rows = rows(&connected, &saved);
    let row = rows
        .iter()
        .find(|row| row["key"] == request["device"])
        .ok_or("Select a reported device or saved profile")?;
    if action == "forget" {
        return forget(request, &saved, row);
    }
    edit_device(request, action, &saved, &connected, row)
}
fn forget(request: &Value, saved: &Value, row: &Value) -> Result<Value> {
    if request["confirmed"] != true {
        return Err("Confirm forgetting this device profile".into());
    }
    let mut updated = object(saved);
    updated.remove(row["key"].as_str().unwrap_or(""));
    save(&Value::Object(updated))?;
    let mut result = snapshot()?;
    result["message"] = json!("Saved profile forgotten. Current device values were not changed.");
    return Ok(result);
}

fn edit_device(
    request: &Value,
    action: &str,
    saved: &Value,
    connected: &[Value],
    row: &Value,
) -> Result<Value> {
    let (field, ident, previous, key) = selected_control(request, action, connected, row)?;
    let record = if saved[key].is_object() {
        saved[key].clone()
    } else {
        json!({"identity":ident,"values":{},"baseline":{}})
    };

    let (overrides, baseline, value) = change(request, action, field, &record, &previous)?;
    exact_device(ident, &devices()?)?;
    apply_value(ident, field, &value)?;
    let mut committed = false;
    let transaction = (|| -> Result<()> {
        confirmed(ident, field, &value)?;
        let mut updated = object(saved);
        if overrides.is_empty() {
            updated.remove(key);
        } else {
            updated.insert(
                key.into(),
                json!({"identity":ident,"values":overrides,"baseline":baseline}),
            );
        }
        save(&Value::Object(updated))?;
        committed = true;
        exact_device(ident, &devices()?)?;
        apply_value(ident, field, &value)?;
        confirmed(ident, field, &value)
    })();
    if let Err(original) = transaction {
        rollback(committed, saved, ident, field, &previous)?;
        return Err(original);
    }
    let mut result = snapshot()?;
    result["message"] = json!(if action == "set" {
        "Device preference saved."
    } else {
        "Previous device value restored."
    });
    Ok(result)
}

fn change(
    request: &Value,
    action: &str,
    field: &Field,
    record: &Value,
    previous: &Value,
) -> Result<(Map<String, Value>, Map<String, Value>, Value)> {
    let mut overrides = values(record, "values");
    let mut baseline = values(record, "baseline");
    let value = if action == "restore" {
        if !overrides.contains_key(field.key) || !baseline.contains_key(field.key) {
            return Err("There is no previous value saved for this option".into());
        }
        overrides.remove(field.key);
        baseline.remove(field.key).unwrap()
    } else {
        let value = request["value"].clone();
        if !valid(field, &value) {
            return Err("Unsupported input option value".into());
        }
        baseline.entry(field.key).or_insert(previous.clone());
        overrides.insert(field.key.into(), value.clone());
        value
    };
    Ok((overrides, baseline, value))
}

fn rollback(
    committed: bool,
    saved: &Value,
    ident: &Value,
    field: &Field,
    previous: &Value,
) -> Result<()> {
    let mut failed = Vec::new();
    if committed && save(saved).is_err() {
        failed.push("saved profile");
    }
    if exact_device(ident, &devices()?)
        .and_then(|_| apply_value(ident, field, previous))
        .and_then(|_| confirmed(ident, field, previous))
        .is_err()
    {
        failed.push("previous device value");
    }
    if !failed.is_empty() {
        return Err(format!(
            "Input update failed and could not restore {}. Refresh to inspect current and saved values.",
            failed.join(", ")
        ));
    }
    Ok(())
}

fn selected_control<'a>(
    request: &Value,
    action: &str,
    connected: &[Value],
    row: &'a Value,
) -> Result<(&'static Field, &'a Value, Value, &'a str)> {
    if !matches!(action, "set" | "restore") || row["editable"] != true {
        return Err("This device cannot be edited independently".into());
    }
    let field = field(request["key"].as_str().unwrap_or("")).ok_or("Unsupported input setting")?;
    let ident = &row["identity"];
    let device = exact_device(ident, connected)?;
    let previous = current_value(&device, field);
    if previous.is_null() {
        return Err("The device does not report this capability".into());
    }
    let key = row["key"].as_str().ok_or("Missing device key")?;
    Ok((field, ident, previous, key))
}
