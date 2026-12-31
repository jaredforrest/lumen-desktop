//! Disposable GTK URI peer. All controls and receipts stay inside the fixture namespace.
use gtk::{gdk, glib, prelude::*};
use serde_json::{Value, json};
use std::{cell::RefCell, fs, path::PathBuf, rc::Rc, time::Duration};
struct Peer {
    state: Value,
    config: Value,
    output: PathBuf,
    failed: bool,
}
fn action(value: u64) -> gdk::DragAction {
    match value {
        1 => gdk::DragAction::COPY,
        2 => gdk::DragAction::MOVE,
        4 => gdk::DragAction::LINK,
        _ => gdk::DragAction::empty(),
    }
}
impl Peer {
    fn save(&self) {
        let temporary = self.output.with_extension("pending");
        let result = fs::write(
            &temporary,
            serde_json::to_vec(&self.state).expect("Serializable peer receipt"),
        )
        .and_then(|()| fs::rename(temporary, &self.output));
        if let Err(error) = result {
            eprintln!("GTK peer receipt failed: {error}");
            std::process::exit(1);
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let control = PathBuf::from(args.next().ok_or("Missing private control path")?);
    let output = PathBuf::from(args.next().ok_or("Missing private receipt path")?);
    if args.next().is_some()
        || !control.starts_with("/artifacts")
        || !output.starts_with("/artifacts")
    {
        return Err("Private artifact paths required".into());
    }
    gtk::init()?;
    let peer = Rc::new(RefCell::new(Peer {
        state: json!({"ready":true,"received":[],"rawReceived":"","consumed":[],"consumerError":"","dragActive":false,
                "receiveAction":0,"finished":0,"action":0,"offerActions":1,"deleteRequests":0,"configGeneration":0}),
        config: json!({}),
        output,
        failed: false,
    }));
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("FilesDropPeer");
    window.set_default_size(650, 900);
    window.set_decorated(false);
    let fixed = gtk::Fixed::new();
    window.add(&fixed);
    let source = gtk::EventBox::new();
    source.set_size_request(220, 100);
    source.add(&gtk::Label::new(Some("Disposable GTK file offer")));
    fixed.put(&source, 60, 60);
    let targets = [gtk::TargetEntry::new(
        "text/uri-list",
        gtk::TargetFlags::OTHER_APP,
        0,
    )];
    source.drag_source_set(
        gdk::ModifierType::BUTTON1_MASK,
        &targets,
        gdk::DragAction::COPY,
    );
    fixed.drag_dest_set(gtk::DestDefaults::ALL, &targets, gdk::DragAction::COPY);
    receiver::connect(&peer, &fixed);
    sender::connect(&peer, &source);
    sender::watch(&peer, source, control);
    window.connect_destroy(|_| gtk::main_quit());
    window.show_all();
    peer.borrow().save();
    gtk::main();
    Ok(())
}
#[path = "gtk-peer/receiver.rs"]
mod receiver;
#[path = "gtk-peer/sender.rs"]
mod sender;
