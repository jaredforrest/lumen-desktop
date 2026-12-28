use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub type Result<T> = std::result::Result<T, String>;
fn integer(value: &Value) -> Option<i64> {
    value.as_i64().filter(|v| *v >= 0)
}
fn numeric(value: &Value) -> Option<f64> {
    value.as_f64().filter(|v| v.is_finite())
}
fn bool_field(value: &Value, key: &str) -> Result<bool> {
    value[key].as_bool().ok_or_else(|| format!("Invalid {key}"))
}
pub fn bounds(value: &Value) -> Result<Value> {
    let mut out = json!({});
    for key in ["x", "y", "width", "height"] {
        let number = numeric(&value[key]).ok_or("Invalid compositor rectangle")?;
        if matches!(key, "width" | "height") && number < 0.0 {
            return Err("Negative compositor dimensions".into());
        }
        out[key] = value[key].clone();
    }
    Ok(out)
}
pub fn relationships(value: &Value) -> Result<Option<Value>> {
    if value.is_null() {
        return Ok(None);
    }
    if !value.is_object()
        || value["version"].as_i64() != Some(1)
        || !value["parent_supported"].is_boolean()
        || (!value["parent"].is_null() && integer(&value["parent"]).is_none())
        || (!value["modal"].is_null() && !value["modal"].is_boolean())
    {
        return Err("Invalid native window relationships".into());
    }
    if value["parent_supported"] == false
        && (!value["parent"].is_null() || !value["modal"].is_null())
    {
        return Err("Unsupported window relationship carries facts".into());
    }
    Ok(Some(
        json!({"parent_supported":value["parent_supported"],"parent":value["parent"],"modal":value["modal"]}),
    ))
}

mod graph;
mod observation;
pub use graph::{activation_target, contexts, tree_context};
pub use observation::snapshot;
#[cfg(test)]
mod tests;
