use super::{
    FileExt, MountExt, Rc, Result, Shared, ToGlibPtr, begin, changed, finish, from_glib_full, json,
};
struct MountCallback(Box<dyn FnOnce(std::result::Result<gio::Mount, glib::Error>)>);
fn find_mount_async(
    file: &gio::File,
    cancellable: &gio::Cancellable,
    callback: impl FnOnce(std::result::Result<gio::Mount, glib::Error>) + 'static,
) {
    unsafe extern "C" fn done(
        source: *mut glib::gobject_ffi::GObject,
        result: *mut gio::ffi::GAsyncResult,
        data: *mut libc::c_void,
    ) {
        let callback = unsafe { Box::from_raw(data.cast::<MountCallback>()) };
        let mut error = std::ptr::null_mut();
        let mount = unsafe {
            gio::ffi::g_file_find_enclosing_mount_finish(source.cast(), result, &mut error)
        };
        let outcome = if error.is_null() {
            Ok(unsafe { from_glib_full(mount) })
        } else {
            Err(unsafe { from_glib_full(error) })
        };
        (callback.0)(outcome);
    }
    let callback = Box::new(MountCallback(Box::new(callback)));
    unsafe {
        gio::ffi::g_file_find_enclosing_mount_async(
            file.to_glib_none().0,
            0,
            cancellable.to_glib_none().0,
            Some(done),
            Box::into_raw(callback).cast(),
        );
    }
}

pub(super) fn mounted(shared: &Shared, id: i64, result: std::result::Result<(), glib::Error>) {
    if !shared.borrow().alive(id) {
        return;
    }
    if let Err(error) = result {
        if error.kind::<gio::IOErrorEnum>() != Some(gio::IOErrorEnum::AlreadyMounted) {
            finish(shared, id, Err(error));
            return;
        }
    }
    let (target, cancellable) = {
        let backend = shared.borrow();
        let op = &backend.operations[&id];
        (
            backend.connection(&op.connection).unwrap().root.clone(),
            op.cancellable.clone(),
        )
    };
    let weak = Rc::downgrade(shared);
    find_mount_async(&target, &cancellable, move |result| {
        if let Some(shared) = weak.upgrade() {
            located(&shared, id, result);
        }
    });
}
fn located(shared: &Shared, id: i64, result: std::result::Result<gio::Mount, glib::Error>) {
    if !shared.borrow().alive(id) {
        return;
    }
    let mount = match result {
        Ok(mount) => mount,
        Err(error) => {
            finish(shared, id, Err(error));
            return;
        }
    };
    let (connection, path, uri) = {
        let backend = shared.borrow();
        let op = &backend.operations[&id];
        let entry = backend.connection(&op.connection).unwrap();
        (
            entry.id.clone(),
            entry
                .root
                .path()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default(),
            entry.uri.clone(),
        )
    };
    {
        let mut backend = shared.borrow_mut();
        let entry = backend.connection_mut(&connection).unwrap();
        entry.mount = Some(mount.clone());
        entry.state = "connected";
        entry.path = path.clone();
        entry.can_disconnect = mount.can_unmount();
        entry.error.clear();
    }
    finish(
        shared,
        id,
        Ok(json!({"connected":true,"path":path,"uri":uri})),
    );
}

pub(super) fn disconnect(shared: &Shared, id: i64, connection: &str) -> Result<()> {
    let mount = {
        let backend = shared.borrow();
        let entry = backend
            .connection(connection)
            .ok_or("This network location is no longer known")?;
        if entry.state != "connected" || !entry.can_disconnect {
            return Err("This network location cannot be disconnected");
        }
        entry
            .mount
            .clone()
            .ok_or("This network location cannot be disconnected")?
    };
    let cancellable = begin(shared, id, "disconnect", connection, 30, true)?;
    {
        let mut backend = shared.borrow_mut();
        let entry = backend.connection_mut(connection).unwrap();
        entry.state = "disconnecting";
        entry.error.clear();
    }
    changed(shared);
    let toolkit = shared.borrow().operations[&id].toolkit.clone().unwrap();
    let weak = Rc::downgrade(shared);
    mount.unmount_with_operation(
        gio::MountUnmountFlags::NONE,
        Some(&toolkit),
        Some(&cancellable),
        move |result| {
            let Some(shared) = weak.upgrade() else { return };
            if !shared.borrow().alive(id) {
                return;
            }
            match result {
                Ok(()) => {
                    disconnected(&shared, id);
                }
                Err(error) => finish(&shared, id, Err(error)),
            }
        },
    );
    Ok(())
}

fn disconnected(shared: &Shared, id: i64) {
    let connection = shared.borrow().operations[&id].connection.clone();
    let generation = {
        let mut backend = shared.borrow_mut();
        let entry = backend.connection_mut(&connection).unwrap();
        entry.state = "disconnected";
        entry.mount = None;
        entry.path.clear();
        entry.can_disconnect = false;
        entry.error.clear();
        entry.generation += 1;
        entry.generation
    };
    shared
        .borrow_mut()
        .operations
        .get_mut(&id)
        .unwrap()
        .generation = generation;
    finish(shared, id, Ok(json!({"disconnected":true})));
}
