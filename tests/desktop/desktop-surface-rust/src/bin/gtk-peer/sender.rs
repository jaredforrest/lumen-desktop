use super::*;

fn finished_action(failed: bool, selected: gdk::DragAction) -> u64 {
    if failed {
        0
    } else if selected == gdk::DragAction::COPY {
        1
    } else if selected == gdk::DragAction::MOVE {
        2
    } else if selected == gdk::DragAction::LINK {
        4
    } else {
        0
    }
}

pub(super) fn connect(peer: &Rc<RefCell<Peer>>, source: &gtk::EventBox) {
    let state = peer.clone();
    source.connect_drag_data_get(move |_, _, selection, _, _| {
        let state = state.borrow();
        let uri = state.config["uri"].as_str().unwrap_or("");
        let success = if state.config["mime"].as_str().unwrap_or("text/uri-list") == "text/uri-list"
        {
            selection.set_uris(&[uri])
        } else {
            selection.set_text(uri)
        };
        if !success {
            eprintln!("GTK peer URI provider rejected payload");
        }
    });
    let state = peer.clone();
    source.connect_drag_begin(move |_, _| {
        let mut state = state.borrow_mut();
        state.failed = false;
        state.state["dragActive"] = json!(true);
        state.save();
    });
    let state = peer.clone();
    source.connect_drag_failed(move |_, _, _| {
        state.borrow_mut().failed = true;
        glib::Propagation::Proceed
    });
    let state = peer.clone();
    source.connect_drag_end(move |_, context| {
        let mut state = state.borrow_mut();
        let selected = context.selected_action();
        let action = finished_action(state.failed, selected);

        let finished = state.state["finished"].as_u64().unwrap_or(0) + 1;
        state.state["finished"] = json!(finished);
        state.state["dragActive"] = json!(false);
        state.state["action"] = json!(action);
        state.state["rawGtkSelectedAction"] = json!(selected.bits());
        state.save();
    });
    let state = peer.clone();
    source.connect_drag_data_delete(move |_, _| {
        let mut state = state.borrow_mut();
        let count = state.state["deleteRequests"].as_u64().unwrap_or(0) + 1;
        state.state["deleteRequests"] = json!(count);
        state.save();
    });
}

pub(super) fn watch(peer: &Rc<RefCell<Peer>>, source: gtk::EventBox, control: PathBuf) {
    let state = peer.clone();
    glib::timeout_add_local(Duration::from_millis(20), move || {
        let next = fs::read(&control)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        if let Some(next) = next {
            let mut state = state.borrow_mut();
            if state.config != next {
                if next["clear"] != state.config["clear"] {
                    state.state["received"] = json!([]);
                    state.state["rawReceived"] = json!("");
                    state.state["consumed"] = json!([]);
                    state.state["consumerError"] = json!("");
                    state.state["receiveAction"] = json!(0);
                }
                let semantic = next["actions"].as_u64().unwrap_or(1);
                let mime = next["mime"].as_str().unwrap_or("text/uri-list");
                let offered = [gtk::TargetEntry::new(mime, gtk::TargetFlags::OTHER_APP, 0)];
                source.drag_source_set(gdk::ModifierType::BUTTON1_MASK, &offered, action(semantic));
                state.state["offerActions"] = json!(semantic);
                state.state["rawGtkOfferedActions"] = json!(action(semantic).bits());
                state.state["configGeneration"] = next["generation"].clone();
                state.config = next;
                state.save();
            }
        }
        glib::ControlFlow::Continue
    });
}
