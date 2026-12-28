use super::*;
pub(super) fn node<'a>(value: &'a Value, key: &str, value_to_find: &str) -> Option<&'a Value> {
    if value[key] == value_to_find {
        return Some(value);
    }
    for field in ["nodes", "floating_nodes"] {
        if let Some(children) = value[field].as_array() {
            for child in children {
                if let Some(found) = node(child, key, value_to_find) {
                    return Some(found);
                }
            }
        }
    }
    None
}
pub(super) fn item(value: &Value) -> Result<&Value> {
    value["preferences"]["desktopItems"]
        .as_array()
        .and_then(|rows| rows.first())
        .ok_or_else(|| fail("Missing widget item"))
}
pub(super) fn card(value: &Value) -> Result<&Value> {
    value["outputs"]
        .as_array()
        .and_then(|outputs| outputs.iter().find(|output| output["name"] == "HEADLESS-1"))
        .and_then(|output| output["items"].as_array())
        .and_then(|items| items.first())
        .ok_or_else(|| fail("Missing widget card"))
}
pub(super) fn number(value: &Value) -> Result<f64> {
    value
        .as_f64()
        .ok_or_else(|| fail("Missing numeric widget value"))
}
pub(super) fn local_point(f: &Fixture, name: &str) -> Result<(i64, i64)> {
    let local: Value = serde_json::from_str(&f.ipc("point", &[name])?)?;
    let tree = f.tree()?;
    let window = node(&tree, "name", "Widget Catalogue").ok_or("Missing catalogue window")?;
    Ok((
        (number(&local["x"])? + number(&window["rect"]["x"])?).round() as i64,
        (number(&local["y"])? + number(&window["rect"]["y"])?).round() as i64,
    ))
}
pub(super) fn widget_point(f: &Fixture, name: &str) -> Result<(i64, i64)> {
    let value: Value = serde_json::from_str(&f.ipc("widgetPoint", &[name])?)?;
    Ok((
        number(&value["x"])?.round() as i64,
        number(&value["y"])?.round() as i64,
    ))
}
