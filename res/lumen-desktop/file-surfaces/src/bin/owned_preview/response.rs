use super::{Arc, Duration, HashMap, Mutex, Ordering, Path, PreviewSession, Value, Worker, json};
fn preview(
    session: &PreviewSession,
    request: &Value,
    id: u64,
    capabilities: &mut HashMap<u64, String>,
) -> Value {
    let result = (|| {
        let path = request["path"]
            .as_str()
            .ok_or("A local absolute preview path is required")?;
        let page = request.get("page").and_then(Value::as_u64).unwrap_or(1);
        session
            .requests
            .register(id, request["token"].as_str())
            .map_err(|error| error.to_string())?;
        session
            .request(
                Path::new(path),
                page,
                &request["identity"],
                request["token"].as_str(),
                Some(id),
            )
            .map_err(|error| error.to_string())
    })();
    match result {
        Ok(value) => {
            if let Some(key) = value["actionCapability"].as_str() {
                capabilities.insert(id, key.to_owned());
            }
            value
        }
        Err(error) => {
            let _ = session
                .requests
                .retire(&[id], None, Duration::from_secs(0), false);
            json!({"reason":"provider_failure","error":error})
        }
    }
}
fn retire(
    session: &PreviewSession,
    request: &Value,
    capabilities: &mut HashMap<u64, String>,
) -> Value {
    let ids = request["requests"]
        .as_array()
        .filter(|ids| ids.len() <= 64)
        .and_then(|ids| ids.iter().map(Value::as_u64).collect::<Option<Vec<_>>>());
    match ids {
        Some(ids) => {
            let keys = ids
                .iter()
                .filter_map(|id| capabilities.remove(id))
                .collect::<Vec<_>>();
            session.actions.retire(&keys);
            match session.requests.retire(
                &ids,
                request["keepSourceToken"].as_str(),
                Duration::from_secs(9),
                true,
            ) {
                Ok(()) => json!({"retired":true}),
                Err(error) => json!({"reason":error.reason,"error":error.message}),
            }
        }
        None => json!({"reason":"invalid_request","error":"Invalid preview release"}),
    }
}
pub(super) fn response(
    session: &PreviewSession,
    request: &Value,
    capabilities: &mut HashMap<u64, String>,
    workers: &Arc<Mutex<HashMap<u64, Worker>>>,
) -> Value {
    let id = request["id"].as_u64().unwrap();
    let action = request["action"].as_str().unwrap_or("");
    let mut value = match action {
        "preview" => preview(session, request, id, capabilities),
        "retire-preview" => retire(session, request, capabilities),
        "cancel-action" => {
            let target = request["target"].as_u64();
            let mut accepted = false;
            if let Some(target) = target {
                if let Some(worker) = workers.lock().unwrap().get(&target) {
                    accepted = worker.capability == request["capability"].as_str().unwrap_or("")
                        && matches!(worker.operation.as_str(), "ocr" | "cutout" | "image-markup");
                    if accepted {
                        worker.cancel.store(true, Ordering::SeqCst);
                    }
                }
            }
            json!({"accepted":accepted})
        }
        _ => json!({"reason":"invalid_request","error":"Invalid preview action"}),
    };
    value["id"] = json!(id);
    value["action"] = json!(action);
    value["generation"] = json!(session.requests.generation());
    if action == "preview" {
        value["sourcePath"] = request["path"].clone();
    }
    value
}
