use super::*;
pub fn differences(before: &Value, after: &Value) -> Vec<Value> {
    let mut values = Vec::new();
    compare(before, after, "", &mut values);
    values
}
fn compare(before: &Value, after: &Value, prefix: &str, values: &mut Vec<Value>) {
    if std::mem::discriminant(before) != std::mem::discriminant(after) {
        values.push(json!({"field":prefix,"before":before,"after":after}));
        return;
    }
    match (before, after) {
        (Value::Object(a), Value::Object(b)) => {
            let keys = a.keys().chain(b.keys()).cloned().collect::<BTreeSet<_>>();
            for key in keys {
                let field = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                compare(
                    a.get(&key).unwrap_or(&Value::Null),
                    b.get(&key).unwrap_or(&Value::Null),
                    &field,
                    values,
                );
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                values.push(json!({"field":prefix,"before":before,"after":after}));
            } else {
                for (index, (left, right)) in a.iter().zip(b).enumerate() {
                    compare(left, right, &format!("{prefix}[{index}]"), values);
                }
            }
        }
        _ => {
            if before != after {
                values.push(json!({"field":prefix,"before":before,"after":after}));
            }
        }
    }
}
