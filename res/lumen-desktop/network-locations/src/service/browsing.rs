use super::{
    FileEnumeratorExt, FileExt, FileExtManual, Rc, Result, Shared, VfsExt, address, begin, cancel,
    finish, json,
};
pub(super) fn browse(shared: &Shared, id: i64, connection: &str, uri: Option<&str>) -> Result<()> {
    let (root, target) = {
        let backend = shared.borrow();
        let entry = backend
            .connection(connection)
            .ok_or("This network location is no longer known")?;
        if entry.state != "connected" {
            return Err("Connect this network location before browsing");
        }
        let uri = address(uri.unwrap_or(&entry.uri), false)
            .map_err(|_| "Enter a valid server address")?;
        (entry.root.clone(), backend.vfs.file_for_uri(&uri))
    };
    if !target.equal(&root) && !target.has_prefix(&root) {
        return Err("Choose a folder inside this network location");
    }
    let retired = {
        let backend = shared.borrow();
        backend
            .operations
            .iter()
            .filter(|(_, op)| op.connection == connection && op.action == "browse")
            .map(|(id, _)| *id)
            .collect::<Vec<_>>()
    };
    for old in retired {
        cancel(shared, old, "A newer folder request replaced this request");
    }
    let cancellable = begin(shared, id, "browse", connection, None)?;
    let folder = Folder {
        target: target.clone(),
        root,
        token: cancellable.clone(),
    };
    let weak = Rc::downgrade(shared);
    target.enumerate_children_async(
        "standard::name,standard::display-name,standard::type,standard::size,time::modified",
        gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
        glib::Priority::DEFAULT,
        Some(&cancellable),
        move |result| {
            let Some(shared) = weak.upgrade() else { return };
            if !shared.borrow().active(id, &folder.token) {
                return;
            }
            match result {
                Ok(enumerator) => {
                    if let Some(op) = shared.borrow_mut().operations.get_mut(&id) {
                        op.enumerator = Some(enumerator.clone());
                    }
                    next_batch(&shared, id, folder, enumerator);
                }
                Err(error) => finish(&shared, id, Err(error)),
            }
        },
    );
    Ok(())
}
struct Folder {
    target: gio::File,
    root: gio::File,
    token: gio::Cancellable,
}
fn next_batch(shared: &Shared, id: i64, folder: Folder, enumerator: gio::FileEnumerator) {
    let cancellable = folder.token.clone();
    let next = enumerator.clone();
    let weak = Rc::downgrade(shared);
    enumerator.next_files_async(
        32,
        glib::Priority::DEFAULT,
        Some(&cancellable),
        move |result| {
            let Some(shared) = weak.upgrade() else { return };
            if !shared.borrow().active(id, &folder.token) {
                return;
            }
            match result {
                Ok(infos) => received_batch(&shared, id, infos, folder, next),
                Err(error) => finish(&shared, id, Err(error)),
            }
        },
    );
}
fn received_batch(
    shared: &Shared,
    id: i64,
    infos: Vec<gio::FileInfo>,
    folder: Folder,
    enumerator: gio::FileEnumerator,
) {
    let (mut rows, scanned) = {
        let mut backend = shared.borrow_mut();
        let Some(op) = backend.operations.get_mut(&id) else {
            return;
        };
        append_rows(op, &infos, &folder.target);
        if !infos.is_empty() && op.rows.len() <= 100 && op.scanned <= 1000 {
            drop(backend);
            next_batch(shared, id, folder, enumerator);
            return;
        }
        (std::mem::take(&mut op.rows), op.scanned)
    };
    let Folder { target, root, .. } = folder;
    rows.sort_by_key(|row| {
        (
            !row["directory"].as_bool().unwrap_or(false),
            row["name"].as_str().unwrap_or("").to_lowercase(),
        )
    });
    let limited = rows.len() > 100 || scanned > 1000;
    rows.truncate(100);
    let parent = target
        .parent()
        .filter(|parent| parent.equal(&root) || parent.has_prefix(&root))
        .and_then(|parent| address(&parent.uri(), true).ok())
        .unwrap_or_default();
    let uri = address(&target.uri(), true).unwrap_or_default();
    let path = target
        .path()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    finish(
        shared,
        id,
        Ok(json!({"rows":rows,"limited":limited,"uri":uri,"parent":parent,"path":path})),
    );
}

fn append_rows(op: &mut super::Operation, infos: &[gio::FileInfo], target: &gio::File) {
    for info in infos {
        let name = info.name();
        let Some(name) = name.to_str() else { continue };
        op.scanned += 1;
        if op.scanned > 1000 {
            break;
        }
        if name.is_empty() || matches!(name, "." | "..") || name.contains(['/', '\0']) {
            continue;
        }
        let child = target.child(name);
        let Ok(uri) = address(&child.uri(), true) else {
            continue;
        };
        let path = child
            .path()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        let path = if path.len() > 4096 {
            String::new()
        } else {
            path
        };
        let display = info.display_name().chars().take(256).collect::<String>();
        op.rows.push(
            json!({"name":if display.is_empty(){name}else{&display},"uri":uri,"path":path,
            "directory":info.file_type()==gio::FileType::Directory,"size":info.size(),
                "modified":info.attribute_uint64("time::modified")}),
        );
        if op.rows.len() > 100 {
            break;
        }
    }
}
