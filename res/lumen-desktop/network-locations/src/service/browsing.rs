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
    let cancellable = begin(shared, id, "browse", connection, 8, false)?;
    shared.borrow_mut().operations.get_mut(&id).unwrap().target = Some(target.clone());
    let weak = Rc::downgrade(shared);
    target.enumerate_children_async(
        "standard::name,standard::display-name,standard::type,standard::size,time::modified",
        gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
        glib::Priority::DEFAULT,
        Some(&cancellable),
        move |result| {
            let Some(shared) = weak.upgrade() else { return };
            if !shared.borrow().alive(id) {
                return;
            }
            match result {
                Ok(enumerator) => {
                    shared
                        .borrow_mut()
                        .operations
                        .get_mut(&id)
                        .unwrap()
                        .enumerator = Some(enumerator);
                    next_batch(&shared, id);
                }
                Err(error) => finish(&shared, id, Err(error)),
            }
        },
    );
    Ok(())
}
fn next_batch(shared: &Shared, id: i64) {
    if !shared.borrow().alive(id) {
        return;
    }
    let (enumerator, cancellable) = {
        let backend = shared.borrow();
        let op = &backend.operations[&id];
        (op.enumerator.clone().unwrap(), op.cancellable.clone())
    };
    let weak = Rc::downgrade(shared);
    enumerator.next_files_async(
        32,
        glib::Priority::DEFAULT,
        Some(&cancellable),
        move |result| {
            let Some(shared) = weak.upgrade() else { return };
            if !shared.borrow().alive(id) {
                return;
            }
            match result {
                Ok(infos) => received_batch(&shared, id, infos),
                Err(error) => finish(&shared, id, Err(error)),
            }
        },
    );
}
fn received_batch(shared: &Shared, id: i64, infos: Vec<gio::FileInfo>) {
    let (target, root) = {
        let backend = shared.borrow();
        let op = &backend.operations[&id];
        (
            op.target.clone().unwrap(),
            backend.connection(&op.connection).unwrap().root.clone(),
        )
    };
    append_rows(shared, id, &infos, &target);
    let continuing = {
        let backend = shared.borrow();
        let op = &backend.operations[&id];
        !infos.is_empty() && op.rows.len() <= 100 && op.scanned <= 1000
    };
    if continuing {
        next_batch(shared, id);
        return;
    }
    let (mut rows, scanned) = {
        let mut backend = shared.borrow_mut();
        let op = backend.operations.get_mut(&id).unwrap();
        (std::mem::take(&mut op.rows), op.scanned)
    };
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

fn append_rows(shared: &Shared, id: i64, infos: &[gio::FileInfo], target: &gio::File) {
    for info in infos {
        let name = info.name();
        let Some(name) = name.to_str() else { continue };
        let mut backend = shared.borrow_mut();
        let op = backend.operations.get_mut(&id).unwrap();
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
