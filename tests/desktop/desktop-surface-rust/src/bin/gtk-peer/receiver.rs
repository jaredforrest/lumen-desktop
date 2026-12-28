use super::*;

fn consume(uri: &str) -> Result<Value, Box<dyn std::error::Error>> {
    if !uri.starts_with("file:///") {
        return Err("Nonlocal offered URI".into());
    }
    let file = gtk::gio::File::for_uri(uri);
    let path = gtk::gio::prelude::FileExt::path(&file).ok_or("Offered URI has no local file")?;
    let mut bytes = Vec::new();
    use std::io::Read;
    fs::File::open(path)?
        .take(1_048_577)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Err("Offered fixture file exceeds budget".into());
    }
    Ok(json!({"uri":uri,"text":String::from_utf8(bytes)?}))
}

pub(super) fn connect(peer: &Rc<RefCell<Peer>>, fixed: &gtk::Fixed) {
    let state = peer.clone();
    fixed.connect_drag_data_received(move |_, context, _, _, data, _, time| {
        let urls = data
            .uris()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        let accepted = !urls.is_empty() && context.actions().contains(gdk::DragAction::COPY);
        if accepted {
            let mut state = state.borrow_mut();
            let mut consumed = Vec::new();
            for uri in &urls {
                let result = consume(uri);

                match result {
                    Ok(value) => consumed.push(value),
                    Err(error) => state.state["consumerError"] = json!(error.to_string()),
                }
            }
            state.state["consumed"] = json!(consumed);
            state.state["received"] = json!(urls);
            state.state["rawReceived"] = json!(String::from_utf8_lossy(&data.data()).to_string());
            state.state["receiveAction"] = json!(1);
            state.save();
        }
        context.drag_finish(accepted, false, time);
    });
}
