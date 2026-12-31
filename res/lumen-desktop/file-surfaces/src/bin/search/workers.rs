use super::{Arc, Duration, HashMap, Index, Mutex, PreviewSession, Value, dispatch, json, thread};

type Capabilities = Arc<Mutex<HashMap<u64, String>>>;
type Emit = Arc<dyn Fn(Value) + Send + Sync>;
pub(super) type Workers = Vec<(bool, thread::JoinHandle<()>)>;
fn prune(workers: &mut Workers) {
    let mut index_worker = 0;
    while index_worker < workers.len() {
        if workers[index_worker].1.is_finished() {
            let (_, worker) = workers.remove(index_worker);
            let _ = worker.join();
        } else {
            index_worker += 1;
        }
    }
}
fn retire(request: &Value, session: &PreviewSession, capabilities: &Capabilities, emit: &Emit) {
    let Some(ids) = request["requests"]
        .as_array()
        .filter(|ids| ids.len() <= 64)
        .and_then(|ids| ids.iter().map(Value::as_u64).collect::<Option<Vec<_>>>())
    else {
        emit(json!({"error":"Invalid search request"}));
        return;
    };
    let keys = {
        // Retirement only revokes access, including after a worker fails.
        let mut entries = capabilities.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        ids.iter().filter_map(|id| entries.remove(id)).collect::<Vec<_>>()
    };
    session.actions.retire(&keys);
    let keep = request["keepSourceToken"].as_str();
    let result = session
        .requests
        .retire(&ids, keep, Duration::from_secs(9), true);
    match result {
        Ok(()) => emit(
            json!({"id":request["id"],"action":"retire-preview","retired":true,
                    "previewGeneration":session.requests.generation()}),
        ),
        Err(error) => emit(
            json!({"id":request["id"],"action":"retire-preview","reason":error.reason,"error":error.message,
                    "previewGeneration":session.requests.generation()}),
        ),
    };
}
pub(super) fn submit(
    workers: &mut Workers,
    index: &Arc<Index>,
    (session, capabilities): (&Arc<PreviewSession>, &Capabilities),
    request: Value,
    emit: &Emit,
) -> bool {
    prune(workers);
    let preview_request = request["action"] == "preview";
    let active = workers
        .iter()
        .filter(|(preview, _)| *preview == preview_request)
        .count();
    if request["action"] != "retire-preview" && active >= if preview_request { 1 } else { 3 } {
        emit(
            json!({"id":request["id"],"action":request["action"],"reason":"busy",
                    "error":"The search provider is still completing requests"}),
        );
        return false;
    }
    if matches!(
        request["action"].as_str(),
        Some("preview" | "retire-preview")
    ) {
        if request["previewGeneration"] != session.requests.generation() {
            emit(json!({"error":"Invalid search request"}));
            return false;
        }
        if request["action"] == "preview" {
            let Some(id) = request["id"].as_u64() else {
                emit(json!({"error":"Invalid search request"}));
                return false;
            };
            if session
                .requests
                .register(id, request["token"].as_str())
                .is_err()
            {
                emit(json!({"error":"Invalid search request"}));
                return false;
            }
        } else {
            retire(&request, session, capabilities, emit);
            return false;
        }
    }
    let index = index.clone();
    let session = session.clone();
    let capabilities = capabilities.clone();
    let emit = emit.clone();
    workers.push((
        preview_request,
        thread::spawn(move || dispatch::dispatch(index, session, capabilities, request, emit)),
    ));
    true
}
