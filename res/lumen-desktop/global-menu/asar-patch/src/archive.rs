use super::{Value, digest, json, word};

pub(super) fn parse_header(raw: &[u8]) -> Result<(Value, usize), String> {
    let header_len = word(raw, 12)?;
    let body_start = 8usize
        .checked_add(word(raw, 4)?)
        .ok_or("Invalid ASAR size")?;
    let header_end = 16usize
        .checked_add(header_len)
        .ok_or("Invalid ASAR header size")?;
    let header: Value =
        serde_json::from_slice(raw.get(16..header_end).ok_or("Truncated ASAR header")?)
            .map_err(|error| error.to_string())?;

    Ok((header, body_start))
}

pub(super) fn read_data<'a>(
    raw: &'a [u8],
    body_start: usize,
    node: &Value,
) -> Result<&'a [u8], String> {
    let offset: usize = node["offset"]
        .as_str()
        .ok_or("Invalid ASAR offset")?
        .parse()
        .map_err(|_| "Invalid ASAR offset")?;
    let size = node["size"].as_u64().ok_or("Invalid ASAR file size")? as usize;
    let start = body_start
        .checked_add(offset)
        .ok_or("Invalid ASAR offset")?;
    let end = start.checked_add(size).ok_or("Invalid ASAR file size")?;
    let original = raw.get(start..end).ok_or("Truncated ASAR body")?;

    Ok(original)
}

fn update_integrity(node: &mut Value, data: &[u8]) -> Result<(), String> {
    let block = node["integrity"]["blockSize"].as_u64().unwrap_or(4_194_304) as usize;
    if block == 0 {
        return Err("Invalid ASAR integrity block size".into());
    }
    node["integrity"] = json!({
        "algorithm": "SHA256", "hash": digest(data), "blockSize": block,
        "blocks": data.chunks(block).map(digest).collect::<Vec<_>>()
    });
    Ok(())
}

pub(super) fn serialize(header: &Value, body: &[u8]) -> Result<Vec<u8>, String> {
    let serialized = serde_json::to_vec(header).map_err(|error| error.to_string())?;
    let mut payload = Vec::new();
    payload.extend_from_slice(&(serialized.len() as u32).to_le_bytes());
    payload.extend_from_slice(&serialized);
    while payload.len() % 4 != 0 {
        payload.push(0);
    }
    let mut output = Vec::new();
    output.extend_from_slice(&4u32.to_le_bytes());
    output.extend_from_slice(&((payload.len() + 4) as u32).to_le_bytes());
    output.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    output.extend_from_slice(&payload);
    output.extend_from_slice(body);
    Ok(output)
}

pub(super) fn append_entry(
    node: &mut Value,
    original: &[u8],
    data: &[u8],
    body: &mut Vec<u8>,
) -> Result<(), String> {
    if data != original && node.get("integrity").is_some() {
        update_integrity(node, data)?;
    }
    node["offset"] = Value::String(body.len().to_string());
    node["size"] = json!(data.len());
    body.extend_from_slice(data);

    Ok(())
}
