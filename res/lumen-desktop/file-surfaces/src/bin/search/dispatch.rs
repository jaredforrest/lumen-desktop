use super::{Arc, Duration, HashMap, Index, Mutex, PreviewSession, Value, json, start_scan};
fn browse(index: &Index, request: &Value) -> lumen_file_surfaces::search::Result<Value> {
    let selected = index.selected(
        request["path"].as_str().ok_or("Missing file path")?,
        request["token"].as_str().ok_or("Missing source token")?,
    )?;
    let target = if request["parent"].as_bool().unwrap_or(false) {
        selected.parent().unwrap_or(&selected).to_path_buf()
    } else {
        selected
    };
    if !target.is_dir() {
        Err("The selected folder is unavailable".into())
    } else {
        Ok(json!({"browse":target}))
    }
}
fn perform(
    index: &Arc<Index>,
    session: &PreviewSession,
    request: &Value,
    action: &str,
) -> lumen_file_surfaces::search::Result<Value> {
    match action {
        "search" => {
            start_scan(index, false);
            index.search(request["query"].as_str().unwrap_or(""))
        }
        "preview" => index.preview(
            session,
            request["id"]
                .as_u64()
                .ok_or("Invalid preview request identity")?,
            request["path"].as_str().ok_or("Missing file path")?,
            request["token"].as_str().ok_or("Missing source token")?,
        ),
        "open" | "parent" => index.open(
            request["path"].as_str().ok_or("Missing file path")?,
            request["token"].as_str().ok_or("Missing source token")?,
            action == "parent",
        ),
        "browse" => browse(index, request),
        "refresh" => {
            start_scan(index, true);
            Ok(json!({}))
        }
        _ => Err("Unknown search command".into()),
    }
}
pub(super) fn dispatch(
    index: Arc<Index>,
    session: Arc<PreviewSession>,
    capabilities: Arc<Mutex<HashMap<u64, String>>>,
    request: Value,
    emit: Arc<dyn Fn(Value) + Send + Sync>,
) {
    let action = request["action"].as_str().unwrap_or("").to_owned();
    let id = request["id"].clone();
    let result = perform(&index, &session, &request, &action).and_then(|value| {
        if action == "preview" {
            if let (Some(request_id), Some(key)) =
                (request["id"].as_u64(), value["actionCapability"].as_str())
            {
                let Ok(mut entries) = capabilities.lock() else {
                    session.actions.retire(&[key.to_owned()]);
                    return Err("Preview capability tracking is unavailable".into());
                };
                entries.insert(request_id, key.to_owned());
            }
        }
        Ok(value)
    });
    match result {
        Ok(mut value) => {
            if let Some(object) = value.as_object_mut() {
                object.insert("id".into(), id);
                object.insert("action".into(), json!(action));
            }
            emit(value);
        }
        Err(_) => {
            if action == "preview" {
                if let Some(request_id) = request["id"].as_u64() {
                    let _ =
                        session
                            .requests
                            .retire(&[request_id], None, Duration::from_secs(0), false);
                }
            }
            emit(json!({
                "id":id, "action":action, "previewGeneration":session.requests.generation(),
                "reason":"provider_failure",
                "error":"The file is unavailable, the query is incomplete, or its application could not be opened"
            }));
        }
    }
}
