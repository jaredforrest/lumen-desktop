use super::{Value, Map, Physical, chord, Binding};
fn bounded(value: Option<&Value>, name: &str, max: usize) -> Result<String, String> {
    let s = value
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Binding requires bounded {name}"))?;
    if s.is_empty() || s.chars().count() > max || s.chars().any(|c| (c as u32) < 32) {
        return Err(format!("Binding requires bounded {name}"));
    }
    Ok(s.into())
}

fn scope(object: &Map<String, Value>) -> Result<(&str, &str, &str), String> {
    let scope = object
        .get("scope")
        .map(Value::as_str)
        .unwrap_or(Some("global"))
        .ok_or("Unknown shortcut scope")?;
    if !["global", "application", "current-application"].contains(&scope) {
        return Err("Unknown shortcut scope".into());
    }
    let app = object
        .get("appId")
        .map(Value::as_str)
        .unwrap_or(Some(""))
        .ok_or("Application scope requires an exact appId")?;
    if scope == "application" && (app.is_empty() || app.contains('*')) {
        return Err("Application scope requires an exact appId".into());
    }
    if scope != "application" && !app.is_empty() {
        return Err("appId is only valid for application scope".into());
    }
    let mode = object
        .get("mode")
        .map(Value::as_str)
        .unwrap_or(Some("default"))
        .ok_or("Mode must be a bounded string")?;
    if mode.is_empty() || mode.chars().count() > 128 {
        return Err("Mode must be a bounded string".into());
    }
    Ok((scope, app, mode))
}
fn physical_binding(object: &Map<String, Value>, chord_text: &str) -> Result<Physical, String> {
    let mut physical = chord(chord_text)?;
    if let Some(trigger) = object.get("trigger") {
        let trigger = trigger.as_str().ok_or("Unknown trigger")?;
        if !["press", "release"].contains(&trigger) {
            return Err("Unknown trigger".into());
        }
        if physical.trigger == "release" && trigger != "release" {
            return Err("Trigger conflicts with release flag".into());
        }
        physical.trigger = trigger.into();
    }
    if let Some(device) = object.get("device") {
        let device = device
            .as_str()
            .ok_or("Device must be a bounded identifier")?;
        if device.is_empty() || device.chars().count() > 256 {
            return Err("Device must be a bounded identifier".into());
        }
        if physical.device != "*" && physical.device != device {
            return Err("Device conflicts with chord option".into());
        }
        physical.device = device.into();
    }
    Ok(physical)
}
pub(super) fn binding(value: Value) -> Result<Binding, String> {
    let object = value
        .as_object()
        .ok_or("Binding has unknown fields or is not an object")?;
    let fields = [
        "id", "action", "chord", "scope", "appId", "mode", "device", "trigger", "owner",
        "fallback", "enabled",
    ];
    if object.keys().any(|key| !fields.contains(&key.as_str())) {
        return Err("Binding has unknown fields or is not an object".into());
    }
    let id = bounded(object.get("id"), "id", 512)?;
    let action = bounded(object.get("action"), "action", 512)?;
    let chord_text = bounded(object.get("chord"), "chord", 512)?;
    let enabled = object
        .get("enabled")
        .map(Value::as_bool)
        .unwrap_or(Some(true))
        .ok_or("Enabled must be boolean")?;
    let (scope, app, mode) = scope(object)?;
    let physical = physical_binding(object, &chord_text)?;
    for field in ["owner", "fallback"] {
        if object.get(field).is_some_and(|v| !v.is_string()) {
            return Err(format!("{field} must be a string"));
        }
    }
    let owner = object
        .get("owner")
        .and_then(Value::as_str)
        .unwrap_or("")
        .into();
    Ok(Binding {
        raw: value.clone(),
        id,
        action,
        chord: chord_text,
        scope: scope.into(),
        app: app.into(),
        mode: mode.into(),
        owner,
        enabled,
        physical,
    })
}
