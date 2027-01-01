//! Same-process X11 window and DBusMenu exporter for the native menu fixture.
mod layout;
mod registration;
use glib::translate::ToGlibPtr;
use gtk::prelude::*;
use layout::layout;
use serde_json::json;
use std::collections::HashMap;
use std::env;
use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Node = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_x11_window_get_xid(window: *mut gdk::ffi::GdkWindow) -> std::os::raw::c_ulong;
}

#[derive(Default)]
struct State {
    revision: u32,
    disabled: bool,
    xid: u32,
    keys: Vec<u32>,
}

#[derive(Clone)]
struct Menu {
    state: Arc<Mutex<State>>,
    output: PathBuf,
    window_commands: mpsc::Sender<bool>,
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(&self, _parent: i32, _depth: i32, _properties: Vec<String>) -> (u32, Node) {
        let state = self.state.lock().unwrap();
        (state.revision, layout(state.disabled))
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    fn event(&self, id: i32, event: &str, _data: OwnedValue, _timestamp: u32) {
        let revision = self.state.lock().unwrap().revision;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.output.join("events.jsonl"))
            .expect("events file");
        writeln!(
            file,
            "{}",
            json!({"id":id,"revision":revision,"event":event,"pid":std::process::id()})
        )
        .expect("event record");
    }

    #[zbus(signal)]
    async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}

#[derive(Clone)]
struct Control(Menu);

#[interface(name = "org.lumen.TestMenuExporter")]
impl Control {
    async fn change(
        &self,
        kind: &str,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        let revision = {
            let mut state = self.0.state.lock().unwrap();
            state.revision = state.revision.wrapping_add(1);
            if kind == "disable" {
                state.disabled = true;
            }
            state.revision
        };
        Menu::layout_updated(&emitter, revision, 0)
            .await
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    fn hide_window(&self) {
        self.0.window_commands.send(false).expect("hide window");
    }

    fn show_window(&self) {
        self.0.window_commands.send(true).expect("show window");
    }

    fn status(&self) -> String {
        let state = self.0.state.lock().unwrap();
        json!({"revision":state.revision,"pid":std::process::id(),"keys":state.keys,"xid":state.xid}).to_string()
    }
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    if args.next().as_deref() != Some("--output") {
        return Err("usage: lumen-menu-exporter-fixture --output DIR".into());
    }
    let output = PathBuf::from(args.next().ok_or("missing output directory")?);
    gtk::init()?;
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Menu Exporter Fixture");
    window.set_default_size(540, 360);
    window.add(&gtk::Label::new(Some("Private exported menu input")));
    let state = Arc::new(Mutex::new(State {
        revision: 1,
        ..State::default()
    }));
    let key_state = state.clone();
    window.connect_key_press_event(move |_, event| {
        key_state.lock().unwrap().keys.push(*event.keyval());
        glib::Propagation::Proceed
    });
    window.connect_destroy(|_| gtk::main_quit());
    window.show_all();
    let gdk_window = window.window().ok_or("window not realized")?;
    if gdk_window.display().type_().name() != "GdkX11Display" {
        return Err("Menu exporter requires an X11 window".into());
    }
    // SAFETY: GTK retains this realized X11 window on the GTK thread while GDK reads its native ID.
    let native = unsafe { gdk_x11_window_get_xid(gdk_window.to_glib_none().0) };
    let xid = u32::try_from(native)?;
    state.lock().unwrap().xid = xid;
    let (sender, receiver) = mpsc::channel();
    let controlled_window = window.clone();
    glib::timeout_add_local(Duration::from_millis(20), move || {
        while let Ok(show) = receiver.try_recv() {
            if show {
                controlled_window.show_all();
            } else {
                controlled_window.hide();
            }
        }
        glib::ControlFlow::Continue
    });
    let menu = Menu {
        state,
        output: output.clone(),
        window_commands: sender,
    };
    registration::start(menu, xid)?;
    fs::write(
        output.join("exporter.json"),
        json!({"pid":std::process::id(),"xid":xid}).to_string(),
    )?;
    gtk::main();
    Ok(())
}
