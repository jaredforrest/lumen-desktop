use lumen_application_lifecycle::{Lifecycle, ObservationStore, mru::History};
use serde_json::{Value, json};
use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::process::{Child, Command};

struct Clients(Vec<Child>);
impl Drop for Clients {
    fn drop(&mut self) {
        for child in &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
fn clients() -> Clients {
    Clients(
        (0..3)
            .map(|_| Command::new("sleep").arg("30").spawn().unwrap())
            .collect(),
    )
}
fn nodes(clients: &Clients, focused: usize) -> Vec<Value> {
    clients.0.iter().enumerate().map(|(i,p)|json!({"id":10+i,"pid":p.id(),"shell":"xdg_shell","window":null,
                "app_id":format!("app{i}"),"focused":i==focused})).collect()
}
struct Directory(std::path::PathBuf);
impl Directory {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("lumen-mru-{name}-{}", std::process::id()));
        fs::create_dir(&p).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).unwrap();
        Self(p)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
const EPOCH: &str = "0123456789abcdef01234567";
const BOOT: &str = "01234567-89ab-cdef-0123-456789abcdef";

// Capture only these three disposable clients, never ambient process data.
// Keep the pre-refresh samples: a later successful probe cannot explain an
// earlier failed identity read or an unexpected pidfd readiness observation.
fn diagnostic(stage: &str, clients: &mut Clients, lifecycle: &Lifecycle) -> Value {
    let children = clients.0.iter_mut().map(|child| {
        let pid = child.id();
        let status = format!("{:?}", child.try_wait());
        let identity = match lumen_application_lifecycle::process_identity(pid) {
            Ok(identity) => json!({"identity": identity}),
            Err(error) => json!({"error": error}),
        };
        let observed = lifecycle.processes.get(&pid).map(|process| {
            let mut fd = libc::pollfd { fd: process.handle.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            // SAFETY: One initialized pollfd is passed by exclusive reference.
            let result = unsafe { libc::poll(&mut fd, 1, 0) };
            let error = (result < 0).then(|| std::io::Error::last_os_error().to_string());
            json!({"identity": process.identity, "pollResult": result, "revents": fd.revents, "pollError": error})
        });
        json!({"pid": pid, "status": status, "current": identity, "observed": observed})
    }).collect::<Vec<_>>();
    json!({"stage": stage, "children": children, "records": lifecycle.records(),
            "windows": format!("{:?}", lifecycle.windows), "order": lifecycle.activation_history.order()})
}

#[test]
fn bounded_client_diagnostics_distinguish_live_and_reaped_processes() {
    let mut clients = clients();
    let mut lifecycle = Lifecycle::default();
    lifecycle.refresh(EPOCH, &nodes(&clients, 0));
    let live = diagnostic("live", &mut clients, &lifecycle);
    assert_eq!(live["children"].as_array().unwrap().len(), 3);
    assert_eq!(live["children"][0]["observed"]["pollResult"], 0);
    assert!(live["children"][0]["current"]["identity"].is_object());
    clients.0[0].kill().unwrap();
    clients.0[0].wait().unwrap();
    let dead = diagnostic("reaped", &mut clients, &lifecycle);
    assert_eq!(dead["children"][0]["observed"]["pollResult"], 1);
    assert!(dead["children"][0]["current"]["error"].is_string());
    assert!(serde_json::to_vec(&dead).unwrap().len() < 16 * 1024);
}

#[path = "mru/receipts.rs"]
mod receipts;
#[path = "mru/recovery.rs"]
mod recovery;
#[test]
fn actual_live_process_order_survives_recovery_and_zero_windows_but_not_replacement_or_epoch() {
    let clients = clients();
    let mut lifecycle = Lifecycle::default();
    for focused in [0, 1, 0, 2] {
        let n = nodes(&clients, focused);
        lifecycle.refresh(EPOCH, &n);
        lifecycle.observe_focus(&n);
    }
    assert_eq!(
        lifecycle.activation_history.order(),
        ["app2", "app0", "app1"]
    );
    lifecycle.refresh(EPOCH, &[]);
    assert!(lifecycle.rows().iter().all(|r| r["zeroWindows"] == true));
    let records = lifecycle.records();
    let history = lifecycle.activation_history.clone();
    drop(lifecycle);
    let root = Directory::new("live");
    let mut store = ObservationStore::new(&root.0, EPOCH, BOOT).unwrap();
    store.save_state(&records, &history).unwrap();
    drop(store);
    let mut store = ObservationStore::new(&root.0, EPOCH, BOOT).unwrap();
    let recovered = store.load_state();
    let mut lifecycle = Lifecycle::default();
    lifecycle.recover(EPOCH, &recovered.processes);
    lifecycle.activation_history = recovered.history;
    lifecycle.prune();
    assert_eq!(lifecycle.activation_history, history);
    let n = nodes(&clients, 1);
    lifecycle.refresh(EPOCH, &n);
    lifecycle.observe_focus(&n);
    assert_eq!(
        lifecycle.activation_history.order(),
        ["app1", "app2", "app0"]
    );
    let mut wrong = n;
    wrong[1]["pid"] = json!(1);
    lifecycle.observe_focus(&wrong);
    assert_eq!(
        lifecycle.activation_history.order(),
        ["app1", "app2", "app0"]
    );
    lifecycle.refresh("a different owned compositor epoch", &[]);
    assert!(lifecycle.activation_history.order().is_empty());
}
