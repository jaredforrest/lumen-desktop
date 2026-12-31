use super::{
    Connection, FileExt, Rc, Result, Shared, Value, VfsExt, address, begin_mount, browse, cancel,
    changed, disconnect, host, json, mounted, new_id, refresh_mounts, response,
};
fn valid_id(value: &str) -> bool {
    value.len() == 32
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn parse(request: &Value) -> Result<(i64, &str)> {
    let data = request.as_object().ok_or("A network request is required")?;
    let id = request["id"]
        .as_i64()
        .filter(|value| (1..=9_007_199_254_740_991).contains(value))
        .ok_or("A positive request ID is required")?;
    let action = request["action"]
        .as_str()
        .ok_or("Unsupported network request fields")?;
    let allowed: &[&str] = match action {
        "status" => &[],
        "connect" => &["uri"],
        "reconnect" | "disconnect" => &["connectionId"],
        "browse" => &["connectionId", "uri"],
        "cancel" => &["target"],
        _ => return Err("Unsupported network request fields"),
    };
    if data
        .keys()
        .any(|key| key != "id" && key != "action" && !allowed.contains(&key.as_str()))
    {
        return Err("Unsupported network request fields");
    }
    Ok((id, action))
}
pub(super) fn dispatch(shared: &Shared, request: &Value) -> Result<()> {
    let (id, action) = parse(request)?;
    if action == "status" {
        refresh_mounts(shared, false);
        response(id, action, shared.borrow().snapshot());
        return Ok(());
    }
    if action == "cancel" {
        let target = request["target"]
            .as_i64()
            .ok_or("Choose an active request to cancel")?;
        cancel(shared, target, "The operation was cancelled");
        response(id, action, json!({"cancelled":target}));
        return Ok(());
    }
    if shared.borrow().operations.contains_key(&id) {
        return Err("This network request ID is already active");
    }
    if shared.borrow().operations.len() >= 8 {
        return Err("Wait for a pending network operation or cancel it");
    }
    if matches!(action, "connect" | "reconnect") {
        return connect(shared, id, action, request);
    }
    other(shared, id, action, request)
}
fn connect(shared: &Shared, id: i64, action: &str, request: &Value) -> Result<()> {
    let connection = if action == "connect" {
        new_connection(shared, request)?
    } else {
        existing_connection(shared, request)?
    };
    shared
        .borrow_mut()
        .connection_mut(&connection)
        .ok_or("This network location is no longer known")?
        .generation += 1;
    let (cancellable, toolkit) = begin_mount(
        shared,
        id,
        if action == "connect" {
            "connect"
        } else {
            "reconnect"
        },
        &connection,
    )?;
    let root = {
        let mut backend = shared.borrow_mut();
        let entry = backend
            .connection_mut(&connection)
            .ok_or("This network location is no longer known")?;
        entry.state = "connecting";
        entry.error.clear();
        entry.path.clear();
        entry.can_disconnect = false;
        entry.root.clone()
    };
    changed(shared);
    let token = cancellable.clone();
    let weak = Rc::downgrade(shared);
    root.mount_enclosing_volume(
        gio::MountMountFlags::NONE,
        Some(&toolkit),
        Some(&cancellable),
        move |result| {
            if let Some(shared) = weak.upgrade() {
                mounted(&shared, id, &token, result);
            }
        },
    );
    return Ok(());
}

fn other(shared: &Shared, id: i64, action: &str, request: &Value) -> Result<()> {
    let connection = request["connectionId"]
        .as_str()
        .filter(|value| valid_id(value))
        .ok_or("Choose a known network location")?;
    if shared.borrow().connection(connection).is_none() {
        return Err("This network location is no longer known");
    }
    match action {
        "disconnect" => disconnect(shared, id, connection),
        "browse" => {
            if !request["uri"].is_null() && !request["uri"].is_string() {
                return Err("Enter a valid server address");
            }
            browse(shared, id, connection, request["uri"].as_str())
        }
        _ => Err("Unsupported network action"),
    }
}

fn new_connection(shared: &Shared, request: &Value) -> Result<String> {
    let uri = address(
        request["uri"]
            .as_str()
            .ok_or("Enter a server address of at most 4096 bytes")?,
        false,
    )?;
    let scheme = uri.split_once(':').ok_or("Enter a valid server address")?.0;
    if !shared.borrow().protocols().contains(&scheme) {
        return Err(
            "This network protocol is unavailable; enable its GVfs provider in the host configuration",
        );
    }
    let key = new_id().ok_or("The network provider could not complete the operation")?;
    let root = shared.borrow().vfs.file_for_uri(&uri);
    shared.borrow_mut().connections.push(Connection {
        id: key.clone(),
        uri: uri.clone(),
        name: host(&uri),
        state: "disconnected",
        path: String::new(),
        error: String::new(),
        root,
        mount: None,
        can_disconnect: false,
        generation: 0,
    });
    Ok(key)
}
fn existing_connection(shared: &Shared, request: &Value) -> Result<String> {
    let key = request["connectionId"]
        .as_str()
        .filter(|value| valid_id(value))
        .ok_or("Choose a known network location")?
        .to_owned();
    {
        let backend = shared.borrow();
        let entry = backend
            .connection(&key)
            .ok_or("This network location is no longer known")?;
        if matches!(
            entry.state,
            "connecting" | "authenticating" | "disconnecting"
        ) {
            return Err("This network location is busy");
        }
        let scheme = entry
            .uri
            .split_once(':')
            .ok_or("Enter a valid server address")?
            .0;
        if !backend.protocols().contains(&scheme) {
            return Err(
                "This network protocol is unavailable; enable its GVfs provider in the host configuration",
            );
        }
    }
    Ok(key)
}
