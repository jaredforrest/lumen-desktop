use super::{MAX_DEPTH, MAX_TOPOLOGY_BYTES, OMIT, Result, Value};
fn value_size(value: &Value) -> Result<usize> {
    let bytes = match value {
        Value::Null => 1,
        Value::Bool(_) => 2,
        Value::Number(_) => 9,
        Value::String(text) => 5_usize
            .checked_add(text.len())
            .ok_or("Guard size overflow")?,
        Value::Array(items) => {
            if items.len() > 8192 {
                return Err("Guard array limit".into());
            }
            5 + items.len()
        }
        Value::Object(fields) => {
            if fields.len() > 8192 {
                return Err("Guard object limit".into());
            }
            fields.keys().try_fold(5_usize, |size, key| {
                size.checked_add(6 + key.len()).ok_or("Guard size overflow")
            })?
        }
    };
    Ok(bytes)
}
pub(super) fn bounded(value: &Value) -> Result<()> {
    let mut pending = vec![(value, 0_usize)];
    let mut used = 0_usize;
    while let Some((value, depth)) = pending.pop() {
        if depth > MAX_DEPTH {
            return Err("Guard topology exceeds depth limit".into());
        }
        let bytes = value_size(value)?;
        used = used
            .checked_add(bytes)
            .filter(|used| *used <= MAX_TOPOLOGY_BYTES)
            .ok_or("Guard raw topology exceeds byte limit")?;
        match value {
            Value::Array(items) => pending.extend(items.iter().map(|v| (v, depth + 1))),
            Value::Object(fields) => pending.extend(fields.values().map(|v| (v, depth + 1))),
            _ => {}
        }
    }
    Ok(())
}
pub(super) fn projection(value: &Value, depth: usize) -> Result<Value> {
    if depth > MAX_DEPTH {
        return Err("Guard topology exceeds depth limit".into());
    }
    Ok(match value {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| projection(item, depth + 1))
                .collect::<Result<_>>()?,
        ),
        Value::Object(fields) => {
            let named = matches!(
                value["type"].as_str(),
                Some("workspace" | "output" | "root")
            );
            Value::Object(
                fields
                    .iter()
                    .filter(|(key, _)| {
                        (!OMIT.contains(&key.as_str())
                            || (named
                                && ["rect", "deco_rect", "window_rect", "geometry"]
                                    .contains(&key.as_str())))
                            && (key.as_str() != "name" || named)
                    })
                    .map(|(key, value)| Ok((key.clone(), projection(value, depth + 1)?)))
                    .collect::<Result<_>>()?,
            )
        }
        value => value.clone(),
    })
}
fn size(out: &[u8]) -> Result<()> {
    if out.len() > MAX_TOPOLOGY_BYTES {
        Err("Guard exceeds byte limit".into())
    } else {
        Ok(())
    }
}
pub(super) fn string(value: &str, out: &mut Vec<u8>) -> Result<()> {
    if value.contains('\0') {
        return Err("NUL is not supported in guard strings".into());
    }
    out.extend_from_slice(
        &u32::try_from(value.len())
            .map_err(|_| "Guard string exceeds limit")?
            .to_be_bytes(),
    );
    out.extend_from_slice(value.as_bytes());
    size(out)
}
fn number(value: &serde_json::Number, out: &mut Vec<u8>) -> Result<()> {
    if let Some(value) = value.as_i64() {
        out.push(2);
        out.extend_from_slice(&value.to_be_bytes());
    } else {
        if value.is_u64() {
            return Err("Guard integer exceeds signed range".into());
        }
        let value = value
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or("Invalid guard number")?;
        out.push(3);
        out.extend_from_slice(&value.to_bits().to_be_bytes());
    }
    Ok(())
}
pub(super) fn canonical(value: &Value, out: &mut Vec<u8>, depth: usize) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err("Guard canonical depth limit".into());
    }
    match value {
        Value::Null => out.push(0),
        Value::Bool(value) => {
            out.push(1);
            out.push(u8::from(*value));
        }
        Value::Number(value) => number(value, out)?,
        Value::String(value) => {
            out.push(4);
            string(value, out)?;
        }
        Value::Array(items) => {
            out.push(5);
            out.extend_from_slice(
                &u32::try_from(items.len())
                    .map_err(|_| "Guard array exceeds limit")?
                    .to_be_bytes(),
            );
            for item in items {
                canonical(item, out, depth + 1)?;
            }
        }
        Value::Object(fields) => {
            object(fields, out, depth)?;
        }
    }
    size(out)
}

fn object(fields: &serde_json::Map<String, Value>, out: &mut Vec<u8>, depth: usize) -> Result<()> {
    out.push(6);
    out.extend_from_slice(
        &u32::try_from(fields.len())
            .map_err(|_| "Guard object exceeds limit")?
            .to_be_bytes(),
    );
    let mut keys = fields.keys().collect::<Vec<_>>();
    keys.sort();
    for key in keys {
        out.push(4);
        string(key, out)?;
        canonical(&fields[key], out, depth + 1)?;
    }
    Ok(())
}
