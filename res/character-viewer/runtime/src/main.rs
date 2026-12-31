//! GTK window for the standalone character viewer. The input bridge and daemon follow.
mod appearance;
mod bridge;
mod daemon;
mod target;
use bridge::Bridge;
use character_viewer_catalogue::{base_key, catalogue, load_state, render_sections, save_state};
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::{
    AdjustmentExt, AtkObjectExt, BoxExt, ButtonExt, Cast, ContainerExt, EditableExt, EntryExt,
    FlowBoxExt, GtkWindowExt, IconThemeExt, LabelExt, ObjectType, PopoverExt, ScrolledWindowExt,
    SearchEntryExt, StyleContextExt, ToggleButtonExt, WidgetExt, WidgetExtManual,
};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

struct Viewer {
    window: gtk::Window,
    data: Value,
    state: RefCell<Value>,
    state_path: PathBuf,
    section: RefCell<String>,
    expanded: Cell<bool>,
    search: gtk::SearchEntry,
    scroll: gtk::ScrolledWindow,
    empty: gtk::Label,
    sections: gtk::Box,
    categories: RefCell<Vec<(String, gtk::ToggleButton)>>,
    sidebar_buttons: RefCell<Vec<(String, gtk::Button)>>,
    sidebar: gtk::ScrolledWindow,
    details: gtk::Box,
    preview: gtk::Label,
    name: gtk::Label,
    code: gtk::Label,
    insert_button: gtk::Button,
    copy_button: gtk::Button,
    favorite_button: gtk::Button,
    tones: gtk::FlowBox,
    selected: RefCell<Option<Value>>,
    first_button: RefCell<Option<gtk::Button>>,
    buttons: RefCell<Vec<(gtk::Button, Value)>>,
    popover: RefCell<Option<gtk::Popover>>,
    target: Option<Value>,
    bridge: Option<Rc<Bridge>>,
    native: bool,
    generation: u32,
    choosing: Cell<bool>,
}

type Slot = Rc<RefCell<Option<Rc<Viewer>>>>;
mod construction;
mod controls;
mod events;
mod grid;
mod lifecycle;
mod navigation;
mod options;
mod selection;
mod startup;
fn main() {
    let mut arguments = std::env::args_os().skip(1);
    let source = arguments.next().expect("Emoji catalogue path is required");
    let flags = arguments
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let daemon_mode = flags.iter().any(|flag| flag == "--daemon");
    let standalone = flags.iter().any(|flag| flag == "--standalone");
    let status = flags.iter().any(|flag| flag == "--status");
    if !daemon_mode && !standalone {
        if let Ok(response) = daemon::request(if status { "status" } else { "show" }) {
            if status {
                println!("{response}");
            }
            return;
        }
        if status {
            println!("{{\"running\":false}}");
            return;
        }
    }
    let source = std::fs::read_to_string(source).expect("Emoji catalogue is unavailable");
    let state_root = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    let state_path = state_root.join("character-viewer/state.json");
    let data = catalogue(&source);
    let app = "lumen-character-viewer";
    gtk::glib::set_prgname(Some(app));
    gtk::glib::set_application_name("Emoji & Symbols");
    if let Err(error) = target::configure_window() {
        eprintln!("Viewer compositor setup: {error}");
    }
    if daemon_mode {
        startup::serve(data, state_path);
    } else {
        let Some(_lock) =
            daemon::standalone_lock().expect("Cannot lock standalone character viewer")
        else {
            return;
        };
        let target = target::capture();
        startup::initialize();
        let _viewer = Viewer::new(data, state_path, target, None, None, false);
        gtk::main();
    }
}
