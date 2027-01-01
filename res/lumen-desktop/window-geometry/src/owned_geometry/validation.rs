use super::{Result, Value, json, owner_key};
pub(super) fn dimension(value: &Value, low: i64, high: i64) -> Result<i64> {
    value
        .as_i64()
        .filter(|number| *number >= low && *number <= high)
        .ok_or("Invalid owned geometry dimension".into())
}

pub(super) struct SavedGeometry<'a> {
    output: &'a str,
    pub(super) x: i64,
    pub(super) y: i64,
    pub(super) width: i64,
    pub(super) height: i64,
}
pub(super) fn parse(value: &Value) -> Result<SavedGeometry<'_>> {
    let fields = value.as_object().ok_or("Invalid owned geometry record")?;
    if fields.len() != 5
        || !["output", "x", "y", "width", "height"]
            .iter()
            .all(|key| fields.contains_key(*key))
    {
        return Err("Invalid owned geometry record".into());
    }
    let output = value["output"]
        .as_str()
        .filter(|output| {
            !output.is_empty() && output.len() <= 256 && !output.chars().any(|ch| (ch as u32) < 32)
        })
        .ok_or("Invalid owned geometry output")?;
    Ok(SavedGeometry {
        output,
        x: dimension(&value["x"], -32768, 32768)?,
        y: dimension(&value["y"], -32768, 32768)?,
        width: dimension(&value["width"], 1, 32768)?,
        height: dimension(&value["height"], 1, 32768)?,
    })
}
pub fn record(value: &Value) -> Result<Value> {
    let saved = parse(value)?;
    Ok(json!({
        "output": saved.output,
        "x": saved.x,
        "y": saved.y,
        "width": saved.width,
        "height": saved.height,
    }))
}

pub(super) fn document(value: &Value) -> Result<Value> {
    let fields = value.as_object().ok_or("Invalid owned geometry state")?;
    if fields.len() != 2 || value["version"] != 1 || !fields.contains_key("owners") {
        return Err("Invalid owned geometry state".into());
    }
    let owners = value["owners"]
        .as_object()
        .ok_or("Invalid owned geometry owners")?;
    let mut clean = serde_json::Map::new();
    for (key, placement) in owners {
        owner_key(key)?;
        clean.insert(key.clone(), record(placement)?);
    }
    Ok(json!({"version":1,"owners":clean}))
}
