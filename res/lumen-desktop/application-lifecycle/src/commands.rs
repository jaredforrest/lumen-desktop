use super::{Compositor, Monitor, Result, Value, activation, json};
pub(super) fn handle(data: &Value, live: &mut Compositor, state: &mut Monitor) -> Result<()> {
    let action = data["action"].as_str().unwrap_or("");
    if action == "status" {
        state.emit(true, "", None);
        return Ok(());
    }
    if action == "session_cancel" {
        state.session.cancel();
        state.emit(true, "", None);
        return Ok(());
    }
    if action == "focus_native" {
        let request = data["requestId"]
            .as_str()
            .filter(|id| !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control));
        if !state.lifecycle.native_guard_available {
            state.emit(
                true,
                "This compositor does not support guarded window activation.",
                Some(json!({
                    "nativeFocus": {
                        "requestId": request.unwrap_or(""),
                        "requested": false,
                        "unsupported": true,
                        "error": "This compositor does not support guarded window activation. \
                            Window-based controls remain available."
                    }
                })),
            );
            return Ok(());
        }
        return activation::focus(request, data, live, state);
    }
    let result = session_action(action, data, live, state);
    report(result, action, state);
    Ok(())
}
fn session_action(
    action: &str,
    data: &Value,
    live: &mut Compositor,
    state: &mut Monitor,
) -> Result<Option<Value>> {
    if matches!(action, "session_begin" | "session_authorize") {
        state.refresh(live)?;
        let Monitor {
            lifecycle,
            session,
            protocol,
            ..
        } = state;
        let nodes = &live.nodes;
        if action == "session_begin" {
            session.begin(
                data["sessionAction"].as_str().unwrap_or(""),
                nodes,
                lifecycle,
                protocol,
            )?;
            state.emit(true, "", None);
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
    state
        .protocol
        .quit(&mut state.lifecycle, app, data.get("instanceIds"))
        .map(Some)
}
fn report(result: Result<Option<Value>>, action: &str, state: &mut Monitor) {
    match result {
        Ok(Some(result)) => state.emit(true, "", Some(result)),
        Ok(None) => (),
        Err(_) => {
            if action.starts_with("session_") {
                state.session.fail("Session confirmation failed. The session remains open; cancel and start again.");
            }
            let result = json!({"requested":false,"error":"Cooperative Quit is unavailable or the application changed. \
                Use its own Quit command; Force Quit is a separate action."});
            state.emit(true, "", Some(result));
        }
    }
}
