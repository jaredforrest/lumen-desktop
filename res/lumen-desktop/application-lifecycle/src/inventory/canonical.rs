use super::{Result, Value, View, json};
fn text(value: &Value, maximum: usize) -> Result<Value> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    let value = value
        .as_str()
        .filter(|s| s.len() <= maximum && !s.chars().any(char::is_control))
        .ok_or("Invalid inventory text")?;
    Ok(json!(value))
}
fn number(value: &Value, minimum: i64, maximum: i64) -> Result<Value> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    value
        .as_i64()
        .filter(|n| *n >= minimum && *n <= maximum)
        .map(|n| json!(n))
        .ok_or("Invalid inventory number".into())
}
fn relationships(value: &Value) -> Result<Value> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    let object = value
        .as_object()
        .filter(|v| {
            v.len() == 4
                && ["version", "parent_supported", "parent", "modal"]
                    .iter()
                    .all(|k| v.contains_key(*k))
        })
        .ok_or("Invalid inventory relationships")?;
    if object["version"] != 1
        || !object["parent_supported"].is_boolean()
        || !(object["modal"].is_null() || object["modal"].is_boolean())
        || (object["parent_supported"] == false
            && (!object["parent"].is_null() || !object["modal"].is_null()))
    {
        return Err("Invalid inventory relationships".into());
    }
    Ok(json!([
        1,
        object["parent_supported"],
        number(&object["parent"], 0, i64::MAX)?,
        object["modal"]
    ]))
}
pub(super) fn view(node: &Value) -> Result<View> {
    if !node.is_object() {
        return Err("Invalid managed inventory view".into());
    }
    let id = node["id"]
        .as_i64()
        .filter(|id| *id > 0)
        .ok_or("Missing managed view identity")?;
    let foreign = node["foreign_toplevel_identifier"]
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 256 && !id.chars().any(char::is_control))
        .ok_or("Missing managed surface identifier")?;
    let shell = text(&node["shell"], 64)?;
    let pid = number(&node["pid"], -1, i64::from(u32::MAX))?;
    let window = number(&node["window"], 0, i64::from(u32::MAX))?;
    let app = text(&node["app_id"], 256)?;
    let properties = &node["window_properties"];
    if !(properties.is_null() || properties.is_object()) {
        return Err("Invalid inventory X11 properties".into());
    }
    // Reject malformed enabled placement before leasing a scoped preview. Keep
    // its complete bounded value in the digest, separate from native identity.
    lumen_window_policy::projection::parse(node)?;
    let canonical = json!([
        id,
        foreign,
        shell,
        pid,
        window,
        app,
        text(&properties["class"], 256)?,
        text(&properties["instance"], 256)?,
        text(&properties["window_role"], 256)?,
        number(&properties["transient_for"], 0, i64::from(u32::MAX))?,
        relationships(&node["lumen_relationships"])?,
        node.get("lumen_all_desktops")
    ]);
    Ok(View {
        id,
        foreign: foreign.to_owned(),
        node: json!({"id":id,"foreign_toplevel_identifier":foreign,"shell":shell,"pid":pid,"window":window,
                "app_id":app}),
        canonical,
    })
}
pub(super) fn identity(value: &Value) -> Result<Value> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    if !crate::valid_identity(value) {
        return Err("Invalid inventory process identity".into());
    }
    Ok(json!([
        value["pid"],
        value["start"],
        value["device"],
        value["inode"]
    ]))
}
