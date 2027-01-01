use super::{
    Backend, Rc, RefCell, Shared, Value, VolumeMonitorExt, cancel, dispatch, emit, json,
    refresh_mounts,
};
pub fn run() {
    // SAFETY: Set the process mask at service startup before starting input or mount operations.
    unsafe {
        libc::umask(0o077);
    }
    let anonymous_fixture = std::env::args()
        .skip(1)
        .any(|arg| arg == "--anonymous-fixture");
    let shared = initialise(anonymous_fixture);
    let loop_ = glib::MainLoop::new(None, false);
    watch_input(shared.clone(), loop_.clone());
    loop_.run();
    let pending = shared
        .borrow()
        .operations
        .keys()
        .copied()
        .collect::<Vec<_>>();
    for id in pending {
        cancel(&shared, id, "The operation was cancelled");
    }
}

fn initialise(anonymous_fixture: bool) -> Shared {
    let shared = Rc::new(RefCell::new(Backend::new(anonymous_fixture)));
    let monitor = shared.borrow().monitor.clone();
    let weak = Rc::downgrade(&shared);
    monitor.connect_mount_added(move |_, _| {
        if let Some(shared) = weak.upgrade() {
            refresh_mounts(&shared, true);
        }
    });
    let weak = Rc::downgrade(&shared);
    monitor.connect_mount_removed(move |_, _| {
        if let Some(shared) = weak.upgrade() {
            refresh_mounts(&shared, true);
        }
    });
    let weak = Rc::downgrade(&shared);
    monitor.connect_mount_changed(move |_, _| {
        if let Some(shared) = weak.upgrade() {
            refresh_mounts(&shared, true);
        }
    });
    refresh_mounts(&shared, false);
    let mut ready = shared.borrow().snapshot();
    ready["event"] = json!("ready");
    emit(ready);
    shared
}
fn watch_input(input_state: Shared, input_loop: glib::MainLoop) {
    let mut buffer = Vec::new();
    // SAFETY: F_GETFL needs no argument and F_SETFL receives the updated integer stdin flags.
    unsafe {
        let flags = libc::fcntl(0, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(0, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
    glib::unix_fd_add_local(
        0,
        glib::IOCondition::IN | glib::IOCondition::HUP,
        move |fd, _| {
            let mut chunk = [0_u8; 65536];
            // SAFETY: The GLib watch supplies the descriptor and chunk is writable for the entire read.
            let size = unsafe { libc::read(fd, chunk.as_mut_ptr().cast(), chunk.len()) };
            if size == 0 {
                input_state.borrow_mut().closed = true;
                input_loop.quit();
                return glib::ControlFlow::Break;
            }
            if size < 0 {
                return glib::ControlFlow::Continue;
            }
            buffer.extend_from_slice(&chunk[..size as usize]);
            if buffer.len() > 65536 && !buffer.contains(&b'\n') {
                input_state.borrow_mut().closed = true;
                input_loop.quit();
                return glib::ControlFlow::Break;
            }
            while let Some(end) = buffer.iter().position(|byte| *byte == b'\n') {
                let line = buffer.drain(..=end).collect::<Vec<_>>();
                if line.len() > 65536 {
                    emit(json!({"error":"Network request exceeds its size limit"}));
                    continue;
                }
                let parsed = serde_json::from_slice::<Value>(&line);
                let id = parsed
                    .as_ref()
                    .ok()
                    .and_then(|request| request["id"].as_i64());
                let result = parsed
                    .as_ref()
                    .map_err(|_| "Invalid network request")
                    .and_then(|request| dispatch(&input_state, request));
                if let Err(error) = result {
                    emit(json!({"id":id,"error":error}));
                }
            }
            glib::ControlFlow::Continue
        },
    );
}
