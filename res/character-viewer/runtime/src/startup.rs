use super::{
    Bridge, Duration, ErrorKind, IconThemeExt, PathBuf, Rc, RefCell, Slot, Value, Viewer,
    appearance, daemon, target,
};
pub(super) fn initialize() -> Result<(), String> {
    gtk::init().map_err(|e| format!("GTK display is unavailable: {e}"))?;
    appearance::register_font();
    if let (Some(theme), Some(path)) = (
        gtk::IconTheme::default(),
        std::env::var_os("CHARACTER_VIEWER_ICONS"),
    ) {
        theme.append_search_path(&PathBuf::from(path));
    }
    appearance::install();
    Ok(())
}
pub(super) fn serve(data: Value, state_path: PathBuf) -> Result<(), String> {
    let server = daemon::start()?;
    if let Err(error) = initialize() {
        daemon::remove_socket(&server.path);
        return Err(error);
    }
    let bridge = match Bridge::load() {
        Ok(bridge) => Some(bridge),
        Err(error) => {
            eprintln!("Input method unavailable: {error}");
            None
        }
    };
    let slot: Rc<RefCell<Option<Rc<Viewer>>>> = Rc::new(RefCell::new(None));
    watch_input(&slot, &bridge);
    let socket_path = server.path.clone();
    gtk::glib::timeout_add_local(Duration::from_millis(30), move || {
        for _ in 0..8 {
            match server.listener.accept() {
                Ok((client, _)) => {
                    handle(client, &slot, &bridge, &data, &state_path);
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) => {
                    eprintln!("Viewer socket: {error}");
                    break;
                }
            }
        }
        gtk::glib::ControlFlow::Continue
    });
    gtk::main();
    daemon::remove_socket(&socket_path);
    Ok(())
}
fn watch_input(slot: &Slot, bridge: &Option<Rc<Bridge>>) {
    if let Some(input) = bridge.as_ref() {
        let slot = slot.clone();
        let input_for_change = input.clone();
        input.on_change(move || {
            let current = slot.borrow().as_ref().cloned();
            let Some(viewer) = current else { return };
            if viewer.bridge.is_some()
                && (!input_for_change.active() || input_for_change.epoch() != viewer.generation)
            {
                gtk::glib::idle_add_local_once(move || viewer.close());
            }
        });
    }
}
fn handle(
    client: std::os::unix::net::UnixStream,
    slot: &Slot,
    bridge: &Option<Rc<Bridge>>,
    data: &Value,
    state_path: &PathBuf,
) {
    let visible = slot.borrow().is_some();
    let native = slot
        .borrow()
        .as_ref()
        .is_some_and(|viewer| viewer.bridge.is_some());
    let available = bridge.as_ref().is_some_and(|bridge| bridge.available());
    let active = bridge.as_ref().is_some_and(|bridge| bridge.active());
    let slot = slot.clone();
    let data = data.clone();
    let state_path = state_path.clone();
    let bridge = bridge.clone();
    daemon::receive(
        client,
        move || {
            let current = slot.borrow().as_ref().cloned();
            if let Some(window) = current {
                window.close();
            } else {
                let target = target::capture();
                let viewer = Viewer::new(
                    data.clone(),
                    state_path.clone(),
                    target,
                    Some(slot.clone()),
                    bridge.clone(),
                );
                *slot.borrow_mut() = Some(viewer);
            }
            true
        },
        daemon::Status {
            available,
            active,
            visible,
            native,
        },
    );
}
