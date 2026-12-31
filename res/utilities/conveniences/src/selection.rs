use super::{Command, Result, Value, menu, output};
pub(super) fn focused(node: &Value) -> Option<&Value> {
    if node["focused"] == true {
        return Some(node);
    }
    for child in node["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(node["floating_nodes"].as_array().into_iter().flatten())
    {
        if let Some(found) = focused(child) {
            return Some(found);
        }
    }
    None
}
pub(super) fn tree() -> Result<Value> {
    serde_json::from_str(&output("swaymsg", &["-t", "get_tree"])?).map_err(|e| e.to_string())
}
pub(super) fn geometry(rect: &Value) -> Result<String> {
    let (x, y, width, height) = (
        rect["x"].as_i64().ok_or("Invalid window geometry")?,
        rect["y"].as_i64().ok_or("Invalid window geometry")?,
        rect["width"].as_i64().ok_or("Invalid window geometry")?,
        rect["height"].as_i64().ok_or("Invalid window geometry")?,
    );
    if width <= 0 || height <= 0 {
        return Err("The selected window has no capture area.".into());
    }
    Ok(format!("{x},{y} {width}x{height}"))
}
pub(super) fn display() -> Result<Option<String>> {
    let outputs: Value = serde_json::from_str(&output("swaymsg", &["-t", "get_outputs"])?)
        .map_err(|e| e.to_string())?;
    let names = outputs
        .as_array()
        .ok_or("Invalid display list")?
        .iter()
        .filter(|item| item["active"] == true)
        .filter_map(|item| item["name"].as_str())
        .collect::<Vec<_>>();
    if names.is_empty() {
        return Err("No active display found.".into());
    }
    if names.len() == 1 {
        Ok(Some(names[0].into()))
    } else {
        menu("Display", &names)
    }
}
pub(super) fn region() -> Result<Option<String>> {
    let result = Command::new("slurp").output().map_err(|e| e.to_string())?;
    let value = String::from_utf8_lossy(&result.stdout).trim().to_owned();
    Ok((result.status.success() && !value.is_empty()).then_some(value))
}
