use super::{MountOperationExt, ObjectExt, Rc, Shared, changed};
fn authenticating(shared: &Shared, id: i64, token: &gio::Cancellable) {
    let connection = {
        let backend = shared.borrow();
        if !backend.active(id, token) {
            return;
        }
        let Some(op) = backend.operations.get(&id) else {
            return;
        };
        op.connection.clone()
    };
    if let Some(entry) = shared.borrow_mut().connection_mut(&connection) {
        entry.state = "authenticating";
    }
    changed(shared);
}

pub(super) fn watch_authentication(
    shared: &Shared,
    id: i64,
    mount: &gio::MountOperation,
    cancellable: &gio::Cancellable,
) {
    let weak = Rc::downgrade(shared);
    let token = cancellable.clone();
    mount.connect_ask_password(move |_, _, _, _, _| {
        if let Some(shared) = weak.upgrade() {
            authenticating(&shared, id, &token);
        }
    });
    // GTK owns the question dialog and its answers; this signal only changes public state.
    let weak = Rc::downgrade(shared);
    let token = cancellable.clone();
    mount.connect_local("ask-question", false, move |_| {
        if let Some(shared) = weak.upgrade() {
            authenticating(&shared, id, &token);
        }
        None
    });
}
