use super::{BTreeMap, COVERAGE, HashMap, MAX_OBJECTS, MAX_ROWS, Value, json};
fn identifier(value: Option<&Value>) -> Result<u32, String> {
    let value = value.ok_or("Invalid graph identity")?;
    if let Some(number) = value.as_u64() {
        return u32::try_from(number).map_err(|_| "Invalid graph identity".into());
    }
    if let Some(text) = value.as_str() {
        if text.len() <= 10 && !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
            return text.parse().map_err(|_| "Invalid graph identity".into());
        }
    }
    Err("Invalid graph identity".into())
}

fn label(value: Option<&Value>, fallback: &str) -> String {
    let Some(text) = value.and_then(Value::as_str) else {
        return fallback.into();
    };
    if text.trim().is_empty() {
        return fallback.into();
    }
    let filtered: String = text
        .chars()
        .filter(|ch| !ch.is_control())
        .take(160)
        .collect();
    if filtered.is_empty() {
        fallback.into()
    } else {
        filtered
    }
}

type Index = HashMap<u32, Value>;
type Rows = BTreeMap<(String, u32), Value>;
pub(super) fn describe(objects: &Value) -> Result<Value, String> {
    let objects = objects
        .as_array()
        .filter(|objects| objects.len() <= MAX_OBJECTS)
        .ok_or("Unsupported graph size")?;
    let mut indexed = HashMap::new();
    for object in objects {
        let object = object.as_object().ok_or("Invalid graph object")?;
        let id = identifier(object.get("id"))?;
        if indexed.insert(id, Value::Object(object.clone())).is_some() {
            return Err("Duplicate graph identity".into());
        }
    }
    let mut rows: BTreeMap<(String, u32), Value> = BTreeMap::new();
    for object in indexed.values() {
        if let Some((source, target)) = active_link(object)? {
            observe(&indexed, &mut rows, source, target)?;
        }
    }
    let mut result: Vec<Value> = rows.into_values().collect();
    for row in &mut result {
        if let Some(sources) = row.get_mut("sources").and_then(Value::as_array_mut) {
            sources.sort_by_key(|item| {
                item.as_str()
                    .and_then(|item| item.parse::<u32>().ok())
                    .unwrap_or(0)
            });
        }
    }
    Ok(json!({"available":true,"rows":result,"coverage":COVERAGE,"error":""}))
}

fn active_link(object: &Value) -> Result<Option<(u32, u32)>, String> {
    if object["type"] != "PipeWire:Interface:Link" {
        return Ok(None);
    }
    let info = object
        .get("info")
        .and_then(Value::as_object)
        .ok_or("Missing link evidence")?;
    if info.get("state").and_then(Value::as_str) != Some("active") {
        return Ok(None);
    }
    let source = identifier(info.get("output-node-id"))?;
    let target = identifier(info.get("input-node-id"))?;
    Ok(Some((source, target)))
}
fn observe(indexed: &Index, rows: &mut Rows, source: u32, target: u32) -> Result<(), String> {
    let node = indexed.get(&target).ok_or("Incomplete active graph")?;
    let origin = indexed.get(&source).ok_or("Incomplete active graph")?;
    if node["type"] != "PipeWire:Interface:Node" || origin["type"] != "PipeWire:Interface:Node" {
        return Err("Invalid link endpoint".into());
    }
    let empty = json!({});
    let ni = node.get("info").unwrap_or(&empty);
    if !ni.is_object() {
        return Err("Invalid node information".into());
    }
    let props = ni.get("props").unwrap_or(&empty);
    if !props.is_object() {
        return Err("Invalid node metadata".into());
    }
    let kind = match props["media.class"].as_str() {
        Some("Stream/Input/Audio") => "audio-input",
        Some("Stream/Input/Video") => "video-input",
        _ => return Ok(()),
    };

    let cp = client_properties(props, indexed)?;
    let key = (kind.to_owned(), target);
    if !rows.contains_key(&key) {
        if rows.len() >= MAX_ROWS {
            return Err("Capture observation count exceeds supported limit".into());
        }
        let reported = cp
            .and_then(|props| props.get("application.name"))
            .filter(|name| name.as_str().is_some_and(|name| !name.is_empty()))
            .or_else(|| props.get("application.name"));
        rows.insert(key.clone(), json!({"nodeId":target.to_string(),"kind":kind,
                    "reportedApplication":label(reported,"Unidentified client"),"sources":[],
                    "attribution":"Reported PipeWire client metadata; not authenticated application identity"}));
    }
    let sources = rows
        .get_mut(&key)
        .and_then(|row| row.get_mut("sources"))
        .and_then(Value::as_array_mut)
        .ok_or("Invalid observation")?;
    if !sources
        .iter()
        .any(|item| item.as_str() == Some(&source.to_string()))
    {
        sources.push(json!(source.to_string()));
    }
    Ok(())
}
fn client_properties<'a>(props: &Value, indexed: &'a Index) -> Result<Option<&'a Value>, String> {
    let client = if props.get("client.id").is_some() {
        indexed.get(&identifier(props.get("client.id"))?)
    } else {
        None
    };
    let ci = client
        .filter(|client| client["type"] == "PipeWire:Interface:Client")
        .and_then(|client| client.get("info"));
    if ci.is_some_and(|info| !info.is_object()) {
        return Err("Invalid client information".into());
    }
    let cp = ci.and_then(|info| info.get("props"));
    if cp.is_some_and(|props| !props.is_object()) {
        return Err("Invalid client metadata".into());
    }
    Ok(cp)
}
