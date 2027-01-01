use super::{
    Cooperative, Lifecycle, ObservationStore, PathBuf, Result, SessionEnd, UnixStream, Value,
    activation, emit, json, refresh,
};
pub(super) fn handle(
    data: &Value,
    events: &mut UnixStream,
    nodes: &mut Vec<Value>,
    query: &mut UnixStream,
    path: &PathBuf,
    expected: &str,
    lifecycle: &mut Lifecycle,
    session: &mut SessionEnd,
    protocol: &Cooperative,
    store: &mut Option<ObservationStore>,
    last: &mut Option<String>,
) -> Result<()> {
    let action = data["action"].as_str().unwrap_or("");
    if action == "status" {
        emit(true, lifecycle, session, store, last, "", None);
        return Ok(());
    }
    if action == "session_cancel" {
        session.cancel();
        emit(true, lifecycle, session, store, last, "", None);
        return Ok(());
    }
    if action == "focus_native" {
        let request = data["requestId"]
            .as_str()
            .filter(|id| !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control));
        if !lifecycle.native_guard_available {
            emit(
                true,
                lifecycle,
                session,
                store,
                last,
                "This compositor does not support guarded window activation.",
                Some(
                    json!({
                        "nativeFocus": {
                            "requestId": request.unwrap_or(""),
                            "requested": false,
                            "unsupported": true,
                            "error": "This compositor does not support guarded window activation. \
                                Window-based controls remain available."
                        }
                    }),
                ),
            );
            return Ok(());
        }
        return activation::focus(
            request, data, events, nodes, query, path, expected, lifecycle, session, protocol,
            store, last,
        );
    }
    let result = session_action(
        action, data, nodes, query, path, expected, lifecycle, session, protocol, store, last,
    );
    report(result, action, lifecycle, session, store, last);
    Ok(())
}
fn session_action(
    action: &str,
    data: &Value,
    nodes: &mut Vec<Value>,
    query: &mut UnixStream,
    path: &PathBuf,
    expected: &str,
    lifecycle: &mut Lifecycle,
    session: &mut SessionEnd,
    protocol: &Cooperative,
    store: &mut Option<ObservationStore>,
    last: &mut Option<String>,
) -> Result<Option<Value>> {
    if matches!(action, "session_begin" | "session_authorize") {
        *nodes = refresh(
            query, path, expected, lifecycle, session, protocol, store, last,
        )?;
        if action == "session_begin" {
            session.begin(
                data["sessionAction"].as_str().unwrap_or(""),
                nodes,
                lifecycle,
                protocol,
            )?;
            emit(true, lifecycle, session, store, last, "", None);
            return Ok(None);
        }
        let authorization = session.authorize(
            data["token"].as_str().unwrap_or(""),
            nodes,
            lifecycle,
            protocol,
        )?;
        return Ok(Some(json!({"sessionAuthorization":authorization})));
    }
    if action != "quit" {
        return Err("Unsupported application command".into());
    }
    let app = data["appId"]
        .as_str()
        .ok_or("Unsupported application command")?;
    protocol
        .quit(lifecycle, app, data.get("instanceIds"))
        .map(Some)
}
fn report(
    result: Result<Option<Value>>,
    action: &str,
    lifecycle: &Lifecycle,
    session: &mut SessionEnd,
    store: &mut Option<ObservationStore>,
    last: &mut Option<String>,
) {
    match result {
        Ok(Some(result)) => emit(true, lifecycle, session, store, last, "", Some(result)),
        Ok(None) => (),
        Err(_) => {
            if action.starts_with("session_") {
                session.fail("Session confirmation failed. The session remains open; cancel and start again.");
            }
            let result = json!({"requested":false,"error":"Cooperative Quit is unavailable or the application changed. \
                Use its own Quit command; Force Quit is a separate action."});
            emit(true, lifecycle, session, store, last, "", Some(result));
        }
    }
}
