use super::{
    CONFIRM_SECONDS, DELETE_SECONDS, File, JobResult, MAX_BYTES, MAX_ERROR_BYTES, MAX_ITEMS,
    MAX_MANIFEST_BYTES, MAX_NODES, MAX_PUBLIC_BYTES, PREPARE_SECONDS, PUBLIC_ENVELOPE_BYTES, Read,
    Value, json, python_json,
};
pub(super) fn encoded_size(value: &Value) -> usize {
    python_json(value).len()
}

pub(super) fn bounded_public(value: Value) -> JobResult<Value> {
    if encoded_size(&value) + PUBLIC_ENVELOPE_BYTES > MAX_PUBLIC_BYTES {
        return Err(
            "Trash result exceeds the supported transport budget; retained journal was not changed"
                .into(),
        );
    }
    Ok(value)
}

pub(super) fn limits() -> Value {
    json!({"items":MAX_ITEMS,"nodes":MAX_NODES,"bytes":MAX_BYTES,
        "prepareSeconds":PREPARE_SECONDS,"deleteSeconds":DELETE_SECONDS,
        "confirmationSeconds":CONFIRM_SECONDS,"manifestBytes":MAX_MANIFEST_BYTES,
        "resultBytes":MAX_PUBLIC_BYTES,"errorBytes":MAX_ERROR_BYTES})
}

pub(super) fn token() -> JobResult<String> {
    let mut bytes = [0_u8; 24];
    File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(|error| error.to_string())?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub(super) fn token_value(value: &Value) -> JobResult<&str> {
    value
        .as_str()
        .filter(|text| {
            text.len() == 48
                && text
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
        .ok_or_else(|| "Invalid Trash confirmation".into())
}

pub(super) fn identity_component(value: &Value) -> JobResult<u64> {
    if let Some(text) = value.as_str() {
        if text.is_empty()
            || text.len() > 20
            || text.len() > 1 && text.starts_with('0')
            || !text.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err("Invalid or imprecise file identity".into());
        }
        return text
            .parse()
            .map_err(|_| "Invalid or imprecise file identity".into());
    }
    value
        .as_u64()
        .filter(|value| *value <= 9_007_199_254_740_991)
        .ok_or_else(|| "Invalid or imprecise file identity".into())
}

pub(super) fn selected_identity(value: &Value) -> JobResult<(u64, u64)> {
    let fields = value
        .as_object()
        .filter(|fields| {
            fields.len() == 2 && fields.contains_key("device") && fields.contains_key("inode")
        })
        .ok_or("Invalid file identity")?;
    Ok((
        identity_component(&fields["device"])?,
        identity_component(&fields["inode"])?,
    ))
}

pub(super) fn error_fields(error: &str) -> Value {
    let mut value = String::new();
    let mut truncated = false;
    for character in error.chars() {
        value.push(character);
        if encoded_size(&json!(value)) > MAX_ERROR_BYTES {
            value.pop();
            truncated = true;
            break;
        }
    }
    json!({"error":value,"errorTruncated":truncated})
}
