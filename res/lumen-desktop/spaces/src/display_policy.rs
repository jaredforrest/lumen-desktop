//! Display identity, preference, and observer projection shared by the desktop shell.
use serde_json::{Value, json};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::PathBuf;

type Result<T> = std::result::Result<T, String>;

fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|word| {
        !word.is_empty() && word.chars().count() <= 512 && !word.chars().any(char::is_control)
    })
}

pub fn identity_record(key: &str) -> Result<Value> {
    if let Some(name) = key.strip_prefix("connector:") {
        if text(&json!(name)).is_some() {
            return Ok(
                json!({"kind":"connector","name":name,"make":null,"model":null,"serial":null}),
            );
        }
    }
    if let Some(encoded) = key.strip_prefix("display:") {
        let fields: Value =
            serde_json::from_str(encoded).map_err(|_| "Invalid display identity metadata")?;
        let Some(fields) = fields.as_array().filter(|fields| fields.len() == 3) else {
            return Err("Invalid typed display identity".into());
        };
        if fields.iter().all(|field| text(field).is_some())
            && !["Unknown", "0"].contains(&fields[2].as_str().unwrap_or(""))
            && serde_json::to_string(fields).map_err(|error| error.to_string())? == encoded
        {
            return Ok(
                json!({"kind":"display","name":null,"make":fields[0],"model":fields[1],"serial":fields[2]}),
            );
        }
    }
    Err("Invalid typed display identity".into())
}

pub fn identity_key(record: &Value) -> Result<Option<String>> {
    if record.is_null() {
        return Ok(None);
    }
    let Some(fields) = record.as_object() else {
        return Err("Invalid primary display identity".into());
    };
    if fields
        .keys()
        .any(|key| !["kind", "name", "make", "model", "serial"].contains(&key.as_str()))
    {
        return Err("Invalid primary display identity".into());
    }
    let key = match record["kind"].as_str() {
        Some("connector")
            if text(&record["name"]).is_some()
                && ["make", "model", "serial"]
                    .iter()
                    .all(|name| record[*name].is_null()) =>
        {
            format!("connector:{}", record["name"].as_str().unwrap())
        }
        Some("display")
            if record["name"].is_null()
                && ["make", "model", "serial"]
                    .iter()
                    .all(|name| text(&record[*name]).is_some()) =>
        {
            format!(
                "display:{}",
                json!([record["make"], record["model"], record["serial"]])
            )
        }
        _ => return Err("Invalid primary display identity".into()),
    };
    identity_record(&key)?;
    Ok(Some(key))
}

pub fn preferences(value: &Value) -> Result<Value> {
    let fields = value
        .as_object()
        .ok_or("Invalid display-space preferences")?;
    if fields
        .keys()
        .any(|key| !["separateDisplays", "primaryDisplay"].contains(&key.as_str()))
    {
        return Err("Invalid display-space preferences".into());
    }
    let separate = value.get("separateDisplays").unwrap_or(&Value::Bool(true));
    let separate = separate
        .as_bool()
        .ok_or("Display separation must be boolean")?;
    let primary = identity_key(&value["primaryDisplay"])?;
    Ok(json!({"separateDisplays":separate,"primaryDisplay":primary}))
}

pub fn display_identity(output: &Value) -> Result<String> {
    let parts = ["make", "model", "serial"].map(|key| output[key].clone());
    if parts.iter().all(|part| text(part).is_some())
        && !["Unknown", "0"].contains(&parts[2].as_str().unwrap_or(""))
    {
        return Ok(format!("display:{}", json!(parts)));
    }
    let name = text(&output["name"]).ok_or("Invalid display connector identity")?;
    Ok(format!("connector:{name}"))
}

mod settings;
pub use settings::{configured, primary, project, remembered_primary};
mod cohorts;
pub use cohorts::plan;
#[cfg(test)]
mod tests;
