use crate::address::{PROTOCOLS, address};
use gio::prelude::{
    CancellableExt, FileEnumeratorExt, FileExt, FileExtManual, MountExt, MountOperationExt,
    ObjectExt, VfsExt, VolumeMonitorExt,
};
use glib::translate::{ToGlibPtr, from_glib_full};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::rc::Rc;

type Result<T> = std::result::Result<T, &'static str>;
type Shared = Rc<RefCell<Backend>>;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: *mut libc::c_int, argv: *mut *mut *mut libc::c_char) -> libc::c_int;
    fn gtk_mount_operation_new(parent: *mut libc::c_void) -> *mut gio::ffi::GMountOperation;
}

struct Connection {
    id: String,
    uri: String,
    name: String,
    state: &'static str,
    path: String,
    error: String,
    root: gio::File,
    mount: Option<gio::Mount>,
    can_disconnect: bool,
    generation: u64,
}
impl Connection {
    fn public(&self) -> Value {
        json!({"id":self.id,"uri":self.uri,"name":self.name,"state":self.state,
            "path":self.path,"canDisconnect":self.can_disconnect,"error":self.error})
    }
}

struct Operation {
    action: &'static str,
    connection: String,
    generation: u64,
    cancellable: gio::Cancellable,
    toolkit: Option<gio::MountOperation>,
    timer: Option<glib::SourceId>,
    enumerator: Option<gio::FileEnumerator>,
    rows: Vec<Value>,
    scanned: usize,
}

struct Backend {
    monitor: gio::VolumeMonitor,
    vfs: gio::Vfs,
    connections: Vec<Connection>,
    operations: HashMap<i64, Operation>,
    closed: bool,
    anonymous_fixture: bool,
}
impl Backend {
    fn new(anonymous_fixture: bool) -> Self {
        Self {
            monitor: gio::VolumeMonitor::get(),
            vfs: gio::Vfs::default(),
            connections: Vec::new(),
            operations: HashMap::new(),
            closed: false,
            anonymous_fixture,
        }
    }
    fn protocols(&self) -> Vec<&'static str> {
        let available = self.vfs.supported_uri_schemes();
        PROTOCOLS
            .iter()
            .copied()
            .filter(|scheme| available.iter().any(|value| value.as_str() == *scheme))
            .collect()
    }
    fn snapshot(&self) -> Value {
        let protocols = self.protocols();
        json!({"connections":self.connections.iter().map(Connection::public).collect::<Vec<_>>(),
            "protocols":protocols,"available":!protocols.is_empty(),
            "reason":if protocols.is_empty(){
                "Network providers are unavailable; enable the optional GVfs host integration"}else{""}})
    }
    fn connection(&self, id: &str) -> Option<&Connection> {
        self.connections.iter().find(|entry| entry.id == id)
    }
    fn connection_mut(&mut self, id: &str) -> Option<&mut Connection> {
        self.connections.iter_mut().find(|entry| entry.id == id)
    }
    fn active(&self, id: i64, token: &gio::Cancellable) -> bool {
        self.operations
            .get(&id)
            .is_some_and(|op| op.cancellable == *token)
            && self.alive(id)
    }
    fn alive(&self, id: i64) -> bool {
        self.operations
            .get(&id)
            .and_then(|op| {
                self.connection(&op.connection)
                    .map(|entry| entry.generation == op.generation)
            })
            .unwrap_or(false)
    }
}

mod authentication;
mod browsing;
mod events;
mod mounts;
mod operations;
mod refresh;
mod requests;
use browsing::browse;
pub use events::run;
use mounts::{disconnect, mounted};
use operations::{begin, begin_mount, cancel, finish};
use refresh::refresh_mounts;
use requests::dispatch;
fn emit(value: Value) {
    println!("{value}");
    let _ = std::io::stdout().flush();
}
fn response(id: i64, action: &str, mut value: Value) {
    value["id"] = json!(id);
    value["action"] = json!(action);
    emit(value);
}
fn changed(shared: &Shared) {
    let backend = shared.borrow();
    if !backend.closed {
        let mut value = backend.snapshot();
        value["event"] = json!("state");
        emit(value);
    }
}
fn new_id() -> Option<String> {
    Some(
        std::fs::read_to_string("/proc/sys/kernel/random/uuid")
            .ok()?
            .trim()
            .replace('-', ""),
    )
}
fn host(uri: &str) -> String {
    glib::Uri::parse(uri, glib::UriFlags::NONE)
        .ok()
        .and_then(|value| value.host().map(|host| host.to_string()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retired_callbacks_cannot_update_a_reused_request_id() -> Result<()> {
        let shared = Rc::new(RefCell::new(Backend::new(true)));
        let uri = "smb://server/share";
        shared.borrow_mut().connections.push(Connection {
            id: "test".into(),
            uri: uri.into(),
            name: "server".into(),
            state: "connected",
            path: String::new(),
            error: String::new(),
            root: gio::File::for_uri(uri),
            mount: None,
            can_disconnect: true,
            generation: 0,
        });
        let old = begin(&shared, 1, "browse", "test", None)?;
        cancel(&shared, 1, "cancelled");
        let new = begin(&shared, 1, "browse", "test", None)?;
        assert!(!shared.borrow().active(1, &old));
        assert!(shared.borrow().active(1, &new));
        shared.borrow_mut().connections[0].generation += 1;
        assert!(!shared.borrow().active(1, &new));
        cancel(&shared, 1, "cancelled");
        Ok(())
    }
}
