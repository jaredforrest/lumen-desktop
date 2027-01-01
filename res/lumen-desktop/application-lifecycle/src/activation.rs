use super::{
    Cooperative, Duration, Instant, Lifecycle, ObservationStore, PathBuf, Result, SessionEnd,
    UnixStream, Value, emit, epoch, json, pending, receive, send, window_nodes,
};
pub(super) fn focus(
    request: Option<&str>,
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
    let mut uncertain = false;
    let mut retire = false;
    let outcome = (|| -> Result<Value> {
        let request = request.ok_or("Invalid focus request")?;
        let switch_space = data["switchSpace"]
            .as_bool()
            .ok_or("Invalid workspace preference")?;
        let tree = barrier(
            events,
            nodes,
            query,
            path,
            expected,
            lifecycle,
            session,
            protocol,
            store,
            &mut retire,
        )?;
        let plan = validate(data, &tree, switch_space, path, expected, lifecycle)?;
        let initial = &data["initialFocus"];
        let packet =
            lumen_window_policy::guard::packet(&tree, initial, &plan.target, &plan.actions)?;
        let command = lumen_window_policy::guard::command(&packet)?;
        dispatch(query, &command, &mut uncertain)?;
        Ok(
            json!({"requestId":request,"requested":plan.focus_allowed,"conId":plan.target["id"],
                    "foreignId":plan.target["foreign_toplevel_identifier"]}),
        )
    })();
    let result = outcome.unwrap_or_else(|_| focus_failure(request, uncertain));
    emit(
        true,
        lifecycle,
        session,
        store,
        last,
        "",
        Some(json!({"nativeFocus":result})),
    );
    if retire {
        Err("Bounded compositor observation retired".into())
    } else {
        Ok(())
    }
}
fn focus_failure(request: Option<&str>, uncertain: bool) -> Value {
    let detail = if uncertain {
        "The window action may have partially completed. No retry was attempted; \
             check the desktop before opening the switcher again."
    } else {
        "The captured window, process or desktop state changed. Open the switcher again."
    };
    json!({
        "requestId": request.unwrap_or(""),
        "requested": false,
        "uncertain": uncertain,
        "error": detail
    })
}
fn barrier(
    events: &mut UnixStream,
    nodes: &mut Vec<Value>,
    query: &mut UnixStream,
    path: &PathBuf,
    expected: &str,
    lifecycle: &mut Lifecycle,
    session: &mut SessionEnd,
    protocol: &Cooperative,
    store: &mut Option<ObservationStore>,
    retire: &mut bool,
) -> Result<Value> {
    let mut passes = 0;
    let sampling_deadline = Instant::now() + Duration::from_secs(5);
    let tree = loop {
        passes += 1;
        if passes > 3 {
            *retire = true;
            return Err("Compositor remained active during bounded focus barrier".into());
        }
        pending(
            events, nodes, query, path, expected, lifecycle, session, protocol, store,
        )
        .map_err(|e| {
            *retire = true;
            e
        })?
        .ok_or_else(|| {
            *retire = true;
            "Compositor shut down".to_owned()
        })?;
        let tree =
            lumen_application_lifecycle::events::tree(query, sampling_deadline).map_err(|e| {
                *retire = true;
                e
            })?;
        if epoch(path)? != expected {
            return Err("Compositor session changed".into());
        }
        *nodes = window_nodes(&tree)?;
        lifecycle.refresh(expected, nodes);
        let changed = pending(
            events, nodes, query, path, expected, lifecycle, session, protocol, store,
        )
        .map_err(|e| {
            *retire = true;
            e
        })?
        .ok_or_else(|| {
            *retire = true;
            "Compositor shut down".to_owned()
        })?;
        if !changed {
            break tree;
        }
    };
    Ok(tree)
}
fn validate(
    data: &Value,
    tree: &Value,
    switch_space: bool,
    path: &PathBuf,
    expected: &str,
    lifecycle: &Lifecycle,
) -> Result<lumen_window_policy::NativePlan> {
    let inventory = data
        .get("inventoryWitness")
        .ok_or("Missing captured inventory witness")?;
    lifecycle.require_inventory(inventory)?;
    let initial = data
        .get("initialFocus")
        .ok_or("Missing captured source focus")?;
    if !lifecycle.source_focus_matches(initial) {
        return Err("Native focus changed after preview".into());
    }
    let plan = lifecycle.native_focus_plan(&data["capture"], &tree, switch_space)?;
    if epoch(path)? != expected {
        return Err("Compositor session changed".into());
    }
    // Kernel-process witnesses are sampled. The typed compositor guard
    // independently checks actual source/surface topology at dispatch.
    lifecycle.native_focus_plan(&data["capture"], &tree, switch_space)?;
    lifecycle.require_inventory(inventory)?;
    Ok(plan)
}
fn dispatch(query: &mut UnixStream, command: &str, uncertain: &mut bool) -> Result<()> {
    *uncertain = true;
    send(query, 0, &command)?;
    let (kind, reply) = receive(query)?;
    if kind != 0
        || !reply
            .as_array()
            .is_some_and(|rows| rows.len() == 1 && rows.iter().all(|row| row["success"] == true))
    {
        if kind == 0
            && reply.as_array().is_some_and(|rows| {
                rows.len() == 1
                    && rows[0]["error"]
                        .as_str()
                        .is_some_and(|error| error.starts_with("LFG_REJECTED:"))
            })
        {
            *uncertain = false;
        }
        return Err("The compositor rejected guarded activation".into());
    }
    *uncertain = false;
    Ok(())
}
