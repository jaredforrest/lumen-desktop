use super::{Result, Value, json, output, required, set_section, settings};
fn menu_state() -> Result<Value> {
    let raw = output(
        "busctl",
        &[
            "--user",
            "--json=short",
            "call",
            "com.canonical.AppMenu.Registrar",
            "/com/canonical/AppMenu/Registrar",
            "org.lumendesktop.GlobalMenuPrototype",
            "State",
        ],
        5,
    )?;
    let reply: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let encoded = reply["data"][0].as_str().ok_or("Invalid menu response")?;
    serde_json::from_str(encoded).map_err(|e| e.to_string())
}
pub(super) fn clean_label(label: &str) -> String {
    label
        .replace("__", "\0")
        .replace('_', "")
        .replace('\0', "_")
}
fn find_menu(node: &Value, parents: &[String], wanted: &str, matches: &mut Vec<i64>) {
    let label = clean_label(node["label"].as_str().unwrap_or(""));
    let mut path = parents.to_vec();
    if !label.is_empty() {
        path.push(label);
    }
    if node["enabled"] == true
        && node["visible"] == true
        && node["submenu"] != true
        && node["separator"] != true
        && path.join("/") == wanted
    {
        if let Some(id) = node["id"].as_i64() {
            matches.push(id);
        }
    }
    if let Some(children) = node["children"].as_array() {
        for child in children {
            find_menu(child, &path, wanted, matches);
        }
    }
}
pub(super) fn menu(path: &str, app: Option<&str>) -> Result<Value> {
    let state = menu_state()?;
    if let Some(app) = app {
        if state["appName"] != app {
            return Err("This shortcut belongs to another application".into());
        }
    }
    if state["supported"] != true {
        return Err("The focused app has no exported menu".into());
    }
    let mut matches = Vec::new();
    for child in state["menu"]["children"].as_array().ok_or("Invalid menu")? {
        find_menu(child, &[], path, &mut matches);
    }
    if matches.len() != 1 {
        return Err("Menu command is unavailable or ambiguous".into());
    }
    let token = state["token"].as_str().ok_or("Missing menu token")?;
    let raw = output(
        "busctl",
        &[
            "--user",
            "--json=short",
            "call",
            "com.canonical.AppMenu.Registrar",
            "/com/canonical/AppMenu/Registrar",
            "org.lumendesktop.GlobalMenuPrototype",
            "Activate",
            "si",
            token,
            &matches[0].to_string(),
        ],
        5,
    )?;
    let reply: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    if reply["data"][0] != true {
        return Err("Menu focus changed".into());
    }
    Ok(json!({"ok":true}))
}
pub(super) fn save_shortcut(data: &Value) -> Result<Value> {
    let slot = data["slot"].as_i64().ok_or("Invalid slot")?;
    let path = required(data, "path")?;
    let app = required(data, "app")?;
    if !(1..=12).contains(&slot)
        || app.is_empty()
        || app.len() > 256
        || !path.contains('/')
        || path.len() > 512
    {
        return Err("Choose a slot, application and exact menu path such as File/Save".into());
    }
    let mut shortcuts = settings()?["menuShortcuts"].clone();
    shortcuts[slot.to_string()] = json!({"app":app,"path":path});
    set_section("menuShortcuts", &shortcuts)?;
    Ok(json!({"message":format!("Saved Super+Alt+F{slot} in Nix for {app}")}))
}
