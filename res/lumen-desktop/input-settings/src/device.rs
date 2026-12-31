use super::{Digest, FIELDS, Field, Map, Result, Sha256, Value, ipc, json, saved, valid};
fn identity(device: &Value) -> Value {
    json!({"identifier":device["identifier"].as_str().unwrap_or(""),
        "name":device["name"].as_str().unwrap_or(""),"type":device["type"].as_str().unwrap_or("")})
}
fn key_for(value: &Value) -> String {
    format!("{:x}", Sha256::digest(value.to_string().as_bytes()))
}
pub(super) fn safe_identifier(value: &str) -> bool {
    let mut pieces = value.splitn(3, ':');
    let (Some(a), Some(b), Some(c)) = (pieces.next(), pieces.next(), pieces.next()) else {
        return false;
    };
    !a.is_empty()
        && a.bytes().all(|byte| byte.is_ascii_digit())
        && !b.is_empty()
        && b.bytes().all(|byte| byte.is_ascii_digit())
        && (1..=512).contains(&c.len())
        && c.bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.:+()-".contains(&byte))
}
pub(super) fn object(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}
pub(super) fn values(record: &Value, section: &str) -> Map<String, Value> {
    object(&record[section])
        .into_iter()
        .filter(|(_, value)| !value.is_null())
        .collect()
}
fn same_value(actual: &Value, expected: &Value) -> bool {
    if expected.is_boolean() {
        return actual == expected;
    }
    actual
        .as_f64()
        .zip(expected.as_f64())
        .is_some_and(|(a, b)| (a - b).abs() < 0.0001)
}
pub(super) fn current_value(device: &Value, field: &Field) -> Value {
    if !field.types.contains(&device["type"].as_str().unwrap_or("")) {
        return Value::Null;
    }
    let raw = if matches!(field.key, "repeat_rate" | "repeat_delay" | "scroll_factor") {
        &device[field.key]
    } else {
        &device["libinput"][field.source]
    };
    if field.kind == "bool" {
        return match raw.as_str() {
            Some("enabled") => json!(true),
            Some("disabled") => json!(false),
            _ => Value::Null,
        };
    }
    if valid(field, raw) {
        raw.clone()
    } else {
        Value::Null
    }
}

pub(super) fn rows(devices: &[Value], saved: &Value) -> Vec<Value> {
    let mut rows = Vec::new();
    let mut connected = Vec::new();
    for device in devices {
        let ident = identity(device);
        let key = key_for(&ident);
        connected.push(key.clone());
        let matches = devices
            .iter()
            .filter(|item| item["identifier"] == ident["identifier"])
            .count();
        let editable = safe_identifier(ident["identifier"].as_str().unwrap_or("")) && matches == 1;
        let overrides = values(&saved[&key], "values");
        let mut controls = Vec::new();
        for field in FIELDS {
            if !field.types.contains(&ident["type"].as_str().unwrap_or("")) {
                continue;
            }
            let value = current_value(device, field);
            let mut control = json!({"key":field.key,"label":field.label,"kind":field.kind,
                "value":value,"supported":editable && !value.is_null(),
                "saved":overrides.contains_key(field.key),
                "inSync":overrides.get(field.key).is_none_or(|expected| same_value(&value, expected))});
            if field.kind == "number" {
                control["minimum"] = json!(field.min);
                control["maximum"] = json!(field.max);
                control["step"] = json!(field.step);
            }
            controls.push(control);
        }
        let detail = if matches > 1 {
            "Two connected devices share this identifier; separate control is unsafe."
        } else if !editable {
            "This identifier cannot be safely addressed by the supported adapter."
        } else {
            "Changes apply only to this compositor identifier, not every device of this type."
        };
        rows.push(
            json!({"key":key,"identity":ident,"connected":true,"editable":editable,
            "controls":controls,"saved":!overrides.is_empty(),"detail":detail}),
        );
    }
    for (key, record) in object(saved) {
        if !connected.contains(&key) {
            rows.push(json!({"key":key,"identity":record["identity"],"connected":false,"editable":false,
                "controls":[],"saved":true,
                "detail":"Disconnected. Saved preferences apply only when this exact identity returns."}));
        }
    }
    rows.sort_by_key(|row| {
        (
            row["connected"] != true,
            row["identity"]["type"].as_str().unwrap_or("").to_owned(),
            row["identity"]["name"].as_str().unwrap_or("").to_owned(),
            row["key"].as_str().unwrap_or("").to_owned(),
        )
    });
    rows
}
pub(super) fn devices() -> Result<Vec<Value>> {
    ipc(100, "")?
        .as_array()
        .cloned()
        .ok_or("Invalid input inventory".into())
}
pub(super) fn snapshot() -> Result<Value> {
    Ok(json!({"available":true,"devices":rows(&devices()?, &saved()?)}))
}

pub(super) fn exact_device(ident: &Value, devices: &[Value]) -> Result<Value> {
    let matching: Vec<_> = devices
        .iter()
        .filter(|device| device["identifier"] == ident["identifier"])
        .collect();
    if matching.len() != 1 || identity(matching[0]) != *ident {
        return Err(
            "The device disconnected, changed identity or is ambiguous. Refresh before applying."
                .into(),
        );
    }
    Ok(matching[0].clone())
}
pub(super) fn apply_value(ident: &Value, field: &Field, value: &Value) -> Result<()> {
    let identifier = ident["identifier"]
        .as_str()
        .ok_or("Unsupported device option or value")?;
    if !safe_identifier(identifier) || !valid(field, value) {
        return Err("Unsupported device option or value".into());
    }
    let encoded = if value == true {
        "enabled".into()
    } else if value == false {
        "disabled".into()
    } else {
        value.to_string()
    };
    let command = format!("input {} {} {}", json!(identifier), field.key, encoded);
    let result = ipc(0, &command)?;
    if result
        .as_array()
        .is_none_or(|items| items.is_empty() || !items.iter().all(|item| item["success"] == true))
    {
        return Err("The compositor rejected this device setting".into());
    }
    Ok(())
}
pub(super) fn confirmed(ident: &Value, field: &Field, value: &Value) -> Result<()> {
    let device = exact_device(ident, &devices()?)?;
    if !same_value(&current_value(&device, field), value) {
        return Err("The compositor did not confirm the requested setting".into());
    }
    Ok(())
}
