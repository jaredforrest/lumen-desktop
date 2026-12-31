use super::{
    CancellableExt, FileEnumeratorExt, MountOperationExt, ObjectExt, Operation, Rc, Result, Shared,
    Value, changed, from_glib_full, gtk_init_check, gtk_mount_operation_new, json, response,
};
fn reason(error: &glib::Error) -> &'static str {
    match error.kind::<gio::IOErrorEnum>() {
        Some(gio::IOErrorEnum::Cancelled) => "The operation was cancelled",
        Some(gio::IOErrorEnum::NotSupported) => {
            "This network provider is not available in the current session"
        }
        Some(gio::IOErrorEnum::NotMounted) => "The network location is disconnected",
        Some(gio::IOErrorEnum::HostNotFound) => "The server could not be found",
        Some(gio::IOErrorEnum::ConnectionRefused) => "The server refused the connection",
        Some(gio::IOErrorEnum::PermissionDenied) => {
            "The server denied access; check the account in the system dialog"
        }
        Some(gio::IOErrorEnum::TimedOut) => "The network request timed out",
        Some(gio::IOErrorEnum::NotFound) => "This network folder is no longer available",
        _ => "The network provider could not complete the operation",
    }
}
fn operation(anonymous_fixture: bool) -> Result<gio::MountOperation> {
    if anonymous_fixture {
        return Ok(gio::MountOperation::new());
    }
    unsafe {
        if gtk_init_check(std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
            return Err("A graphical session is required for network authentication");
        }
        let value = gtk_mount_operation_new(std::ptr::null_mut());
        if value.is_null() {
            return Err("A graphical session is required for network authentication");
        }
        Ok(from_glib_full(value))
    }
}

fn release(shared: &Shared, id: i64) -> Option<Operation> {
    let mut op = shared.borrow_mut().operations.remove(&id)?;
    if let Some(timer) = op.timer.take() {
        timer.remove();
    }
    if let Some(enumerator) = &op.enumerator {
        enumerator.close_async(glib::Priority::DEFAULT, gio::Cancellable::NONE, |_| {});
    }
    Some(op)
}
pub(super) fn cancel(shared: &Shared, id: i64, message: &str) {
    let Some(op) = release(shared, id) else {
        return;
    };
    op.cancellable.cancel();
    if let Some(toolkit) = op.toolkit {
        toolkit.emit_by_name::<()>("aborted", &[]);
    }
    {
        let mut backend = shared.borrow_mut();
        if let Some(entry) = backend.connection_mut(&op.connection) {
            if matches!(op.action, "connect" | "reconnect" | "disconnect") {
                entry.state = if op.action == "disconnect" {
                    "connected"
                } else {
                    "disconnected"
                };
                entry.error = message.into();
                if op.action != "disconnect" {
                    entry.path.clear();
                }
            }
        }
    }
    response(
        id,
        op.action,
        json!({"connectionId":op.connection,"error":message,"cancelled":true}),
    );
    changed(shared);
}
pub(super) fn finish(shared: &Shared, id: i64, result: std::result::Result<Value, glib::Error>) {
    if !shared.borrow().alive(id) {
        return;
    }
    let Some(op) = release(shared, id) else {
        return;
    };
    let value = match result {
        Ok(mut value) => {
            value["connectionId"] = json!(op.connection);
            value
        }
        Err(error) => {
            let message = reason(&error);
            if matches!(op.action, "connect" | "reconnect" | "disconnect") {
                if let Some(entry) = shared.borrow_mut().connection_mut(&op.connection) {
                    entry.state = if op.action == "disconnect" {
                        "connected"
                    } else {
                        "disconnected"
                    };
                    entry.error = message.into();
                    if op.action != "disconnect" {
                        entry.path.clear();
                    }
                }
            }
            json!({"connectionId":op.connection,"error":message})
        }
    };
    response(id, op.action, value);
    changed(shared);
}
pub(super) fn begin(
    shared: &Shared,
    id: i64,
    action: &'static str,
    connection: &str,
    seconds: u32,
    toolkit: bool,
) -> Result<gio::Cancellable> {
    let (generation, anonymous_fixture) = {
        let backend = shared.borrow();
        (
            backend
                .connection(connection)
                .ok_or("This network location is no longer known")?
                .generation,
            backend.anonymous_fixture,
        )
    };
    let mount = if toolkit {
        Some(operation(anonymous_fixture)?)
    } else {
        None
    };
    let weak = Rc::downgrade(shared);
    let timer = glib::timeout_add_seconds_local(seconds, move || {
        if let Some(shared) = weak.upgrade() {
            cancel(
                &shared,
                id,
                "The network request timed out; retry or check the connection",
            );
        }
        glib::ControlFlow::Break
    });
    if let Some(mount) = &mount {
        watch_authentication(shared, id, mount);
    }
    let cancellable = gio::Cancellable::new();
    shared.borrow_mut().operations.insert(
        id,
        Operation {
            action,
            connection: connection.into(),
            generation,
            cancellable: cancellable.clone(),
            toolkit: mount,
            timer: Some(timer),
            enumerator: None,
            target: None,
            rows: Vec::new(),
            scanned: 0,
        },
    );
    Ok(cancellable)
}
fn authenticating(shared: &Shared, id: i64) {
    let connection = {
        let backend = shared.borrow();
        if !backend.alive(id) {
            return;
        }
        backend.operations[&id].connection.clone()
    };
    if let Some(entry) = shared.borrow_mut().connection_mut(&connection) {
        entry.state = "authenticating";
    }
    changed(shared);
}

fn watch_authentication(shared: &Shared, id: i64, mount: &gio::MountOperation) {
    let weak = Rc::downgrade(shared);
    mount.connect_ask_password(move |_, _, _, _, _| {
        if let Some(shared) = weak.upgrade() {
            authenticating(&shared, id);
        }
    });
    // GTK owns the question dialog and its answers; this signal only changes public state.
    let weak = Rc::downgrade(shared);
    mount.connect_local("ask-question", false, move |_| {
        if let Some(shared) = weak.upgrade() {
            authenticating(&shared, id);
        }
        None
    });
}
