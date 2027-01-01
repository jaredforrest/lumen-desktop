use super::*;

pub(super) fn find_node(node: &Value, predicate: &impl Fn(&Value) -> bool) -> Option<Value> {
    if predicate(node) {
        return Some(node.clone());
    }
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            if let Some(found) = find_node(child, predicate) {
                return Some(found);
            }
        }
    }
    None
}

pub(super) fn i(value: &Value, key: &str) -> Result<i64> {
    value[key]
        .as_i64()
        .ok_or_else(|| fail(format!("Missing integer {key}: {value}")))
}
pub(super) fn f(value: &Value, key: &str) -> Result<f64> {
    value[key]
        .as_f64()
        .ok_or_else(|| fail(format!("Missing number {key}: {value}")))
}
pub(super) fn id(value: &Value) -> Result<i64> {
    i(value, "id")
}
pub(super) fn frame_rect(node: &Value) -> Result<Value> {
    let mut rect = node["rect"].clone();
    let deco = i(&node["deco_rect"], "height")?;
    rect["y"] = json!(i(&rect, "y")? - deco);
    rect["height"] = json!(i(&rect, "height")? + deco);
    Ok(rect)
}
pub(super) fn expected_rect(event: &Value) -> Value {
    json!({"x":event["x"],"y":event["y"],"width":event["width"],"height":event["height"]})
}
pub(super) fn flag(event: &Value, key: &str) -> bool {
    event[key] == true || event[key].as_i64() == Some(1)
}
