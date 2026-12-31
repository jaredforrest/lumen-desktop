use super::{HashSet, Result, Value, json};
pub(super) fn default_profiles() -> Vec<Value> {
    ["quiet", "work", "personal"]
        .into_iter()
        .map(|id| {
            json!({"id":id,
        "name":match id { "quiet" => "Do Not Disturb", "work" => "Work", _ => "Personal" },
        "allowedApps":[],"allowCritical":false,"schedules":[]})
        })
        .collect()
}
fn identity(value: &Value) -> Result<(&str, &str)> {
    let object = value.as_object().ok_or("Invalid Focus profile")?;
    if object.keys().any(|key| {
        !["id", "name", "allowedApps", "allowCritical", "schedules"].contains(&key.as_str())
    }) {
        return Err("Invalid Focus profile".into());
    }
    let id = value["id"].as_str().ok_or("Invalid Focus identity")?;
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
    {
        return Err("Invalid Focus identity".into());
    }
    let name = value["name"].as_str().ok_or("Invalid Focus name")?.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err("Invalid Focus name".into());
    }
    Ok((id, name))
}
fn applications(value: &Value) -> Result<Vec<Value>> {
    let apps = value.get("allowedApps").unwrap_or(&Value::Null);
    let apps = if apps.is_null() && value.get("allowedApps").is_none() {
        vec![]
    } else {
        apps.as_array()
            .cloned()
            .ok_or("Invalid Focus application exceptions")?
    };
    if apps.len() > 100
        || apps.iter().any(|app| {
            app.as_str()
                .is_none_or(|text| text.is_empty() || text.chars().count() > 256)
        })
    {
        return Err("Invalid Focus application exceptions".into());
    }
    let mut unique = Vec::new();
    for app in apps {
        if !unique.contains(&app) {
            unique.push(app);
        }
    }
    Ok(unique)
}
fn validate(schedule: &Value) -> Result<()> {
    let object = schedule.as_object().ok_or("Invalid Focus schedule")?;
    if object.len() != 3
        || !["days", "start", "end"]
            .iter()
            .all(|key| object.contains_key(*key))
    {
        return Err("Invalid Focus schedule".into());
    }
    let days = schedule["days"]
        .as_array()
        .ok_or("Invalid schedule weekdays")?;
    if days.is_empty() || days.len() > 7 {
        return Err("Invalid schedule weekdays".into());
    }
    let mut seen = HashSet::new();
    for day in days {
        let value = day
            .as_u64()
            .filter(|value| *value <= 6)
            .ok_or("Invalid schedule weekdays")?;
        if !seen.insert(value) {
            return Err("Invalid schedule weekdays".into());
        }
    }
    let start = schedule["start"]
        .as_u64()
        .filter(|value| *value < 1440)
        .ok_or("Invalid schedule time")?;
    let end = schedule["end"]
        .as_u64()
        .filter(|value| *value < 1440)
        .ok_or("Invalid schedule time")?;
    if start == end {
        return Err("Invalid schedule time".into());
    }
    Ok(())
}
pub(super) fn profile(value: &Value) -> Result<Value> {
    let (id, name) = identity(value)?;
    let unique = applications(value)?;
    let critical = match value.get("allowCritical") {
        None => false,
        Some(item) => item
            .as_bool()
            .ok_or("Invalid critical notification permission")?,
    };
    let schedules = match value.get("schedules") {
        None => vec![],
        Some(item) => item.as_array().cloned().ok_or("Invalid Focus schedules")?,
    };
    if schedules.len() > 16 {
        return Err("Invalid Focus schedules".into());
    }
    for schedule in &schedules {
        validate(schedule)?;
    }
    Ok(
        json!({"id":id,"name":name,"allowedApps":unique,"allowCritical":critical,"schedules":schedules}),
    )
}
