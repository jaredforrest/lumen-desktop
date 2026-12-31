use super::{
    Connection, FileExt, HashSet, MountExt, Shared, VfsExt, VolumeMonitorExt, address, cancel,
    changed, host, new_id,
};
pub(super) fn refresh_mounts(shared: &Shared, notify: bool) {
    let mounts = shared.borrow().monitor.mounts();
    let mut present = HashSet::new();
    for mount in mounts {
        if let Some(id) = register(shared, mount) {
            present.insert(id);
        }
    }
    let mut retired = Vec::new();
    {
        let mut backend = shared.borrow_mut();
        for entry in &mut backend.connections {
            if entry.mount.is_some()
                && !present.contains(&entry.id)
                && entry.state != "disconnecting"
            {
                entry.state = "disconnected";
                entry.mount = None;
                entry.path.clear();
                entry.can_disconnect = false;
                entry.error = "The network location disconnected".into();
                entry.generation += 1;
                retired.push(entry.id.clone());
            }
        }
    }
    for connection in retired {
        let ids = {
            let backend = shared.borrow();
            backend
                .operations
                .iter()
                .filter(|(_, op)| op.connection == connection)
                .map(|(id, _)| *id)
                .collect::<Vec<_>>()
        };
        for id in ids {
            cancel(shared, id, "The network location disconnected");
        }
    }
    if notify {
        changed(shared);
    }
}

fn register(shared: &Shared, mount: gio::Mount) -> Option<String> {
    let Ok(uri) = address(&mount.root().uri(), true) else {
        return None;
    };
    let root = shared.borrow().vfs.file_for_uri(&uri);
    let existing = {
        let backend = shared.borrow();
        backend
            .connections
            .iter()
            .find(|entry| entry.mount.as_ref() == Some(&mount))
            .or_else(|| {
                backend.connections.iter().find(|entry| {
                    matches!(
                        entry.state,
                        "connecting" | "authenticating" | "disconnected"
                    ) && (entry.root.equal(&root) || entry.root.has_prefix(&root))
                })
            })
            .map(|entry| entry.id.clone())
    };
    let id = match existing {
        Some(id) => id,
        None => {
            let Some(id) = new_id() else { return None };
            shared.borrow_mut().connections.push(Connection {
                id: id.clone(),
                uri: uri.clone(),
                name: host(&uri),
                state: "connected",
                path: String::new(),
                error: String::new(),
                root: root.clone(),
                mount: None,
                can_disconnect: false,
                generation: 0,
            });
            id
        }
    };
    let mut backend = shared.borrow_mut();
    let entry = backend.connection_mut(&id).unwrap();
    entry.mount = Some(mount.clone());
    if !matches!(
        entry.state,
        "connecting" | "authenticating" | "disconnecting"
    ) {
        entry.state = "connected";
        entry.path = entry
            .root
            .path()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        entry.can_disconnect = mount.can_unmount();
        entry.error.clear();
    }
    Some(id)
}
