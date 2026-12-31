use lumen_application_lifecycle::{Lifecycle, ObservationStore, windows::History};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::{Child, Command},
};
const EPOCH: &str = "0123456789abcdef01234567";
const BOOT: &str = "01234567-89ab-cdef-0123-456789abcdef";
struct Owners(Vec<Child>);
impl Drop for Owners {
    fn drop(&mut self) {
        for child in &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
fn owners() -> Owners {
    Owners(
        (0..2)
            .map(|_| Command::new("sleep").arg("30").spawn().unwrap())
            .collect(),
    )
}
#[test]
fn same_executable_process_is_not_the_registered_owner() {
    let owners = owners();
    let node = |index: usize| json!({"id":index+1,"pid":owners.0[index].id(),"app_id":"independent.external",
            "window":null,"shell":"xdg_shell","foreign_toplevel_identifier":format!("surface-{index}")});
    let mut lifecycle = Lifecycle::default();
    lifecycle.bind_shell_owner(owners.0[0].id());
    assert!(lifecycle.native_coverage_complete(&[node(0)]));
    assert!(!lifecycle.native_coverage_complete(&[node(1)]));
    assert!(!lifecycle.native_coverage_complete(&[node(0), node(1)]));
    lifecycle.shell_owner = None;
    assert!(!lifecycle.native_coverage_complete(&[node(0)]));
}
fn nodes(owners: &Owners, focused: i64) -> Vec<Value> {
    [(11,0,"app"),(12,0,"app"),(13,1,"other")].into_iter().map(|(id,pid,app)|json!({"id":id,"type":"con",
                "pid":owners.0[pid].id(),"app_id":app,"name":"identical","shell":"xdg_shell","window":null,
                "foreign_toplevel_identifier":format!("surface-{id}"),"focused":id==focused,
                "lumen_state":{"version":1,"hidden":false,"minimised":false,"restore_workspace":"one"},
                "lumen_relationships":{"version":1,"parent_supported":true,"parent":null,"modal":null}})).collect()
}
fn tree(nodes: &[Value]) -> Value {
    json!({"type":"root","nodes":[{"type":"workspace","name":"one","nodes":nodes}]})
}
fn capture(l: &Lifecycle, id: i64) -> Value {
    l.window_history
        .captures(l)
        .into_iter()
        .find(|c| c["conId"] == id)
        .unwrap()
}
struct Dir(std::path::PathBuf);
impl Dir {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("lumen-window-order-{}", std::process::id()));
        fs::create_dir(&p).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).unwrap();
        Self(p)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn exact_duplicate_title_window_order_reopens_and_reused_id_cannot_inherit() {
    let owners = owners();
    let directory = Dir::new();
    let mut lifecycle = Lifecycle::default();
    for id in [11, 12, 13] {
        let n = nodes(&owners, id);
        lifecycle.refresh(EPOCH, &n);
        lifecycle.observe_focus(&n);
    }
    let chosen = capture(&lifecycle, 12);
    let initial = lifecycle.current_source_focus.clone();
    assert_eq!(
        lifecycle
            .window_history
            .captures(&lifecycle)
            .iter()
            .map(|c| c["conId"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        [13, 12, 11]
    );
    let (_store, mut reopened, current) = reopen(&directory, &lifecycle, &owners);
    let mut mixed = current.clone();
    mixed.push(
        json!({"id":14,"pid":owners.0[0].id(),"window":999,"app_id":null,"shell":"xwayland"}),
    );
    assert!(!reopened.native_coverage_complete(&mixed));
    // The planner remains bounded to captured process members. Preview inventory
    // validation at the broker boundary now handles unrelated unsupported views.
    assert!(
        reopened
            .native_focus_plan(&chosen, &tree(&mixed), true)
            .is_ok()
    );
    let mut unregistered = current.clone();
    unregistered.push(json!({"id":15,"pid":owners.0[0].id(),"app_id":null,"shell":"xdg_shell","window":null,
                "foreign_toplevel_identifier":"unknown"}));
    assert!(!reopened.native_coverage_complete(&unregistered));
    assert_eq!(capture(&reopened, 12), chosen);
    assert!(reopened.source_focus_matches(&initial));
    let plan = reopened
        .native_focus_plan(&chosen, &tree(&current), true)
        .unwrap();
    assert_eq!(plan.command.as_deref(), Some("[con_id=12] focus"));
    check_replacement(&mut reopened, &current, &chosen);
    let changed_focus = nodes(&owners, 11);
    reopened.refresh(EPOCH, &changed_focus);
    assert!(!reopened.source_focus_matches(&initial));
    reopened.refresh("fedcba9876543210fedcba98", &changed_focus);
    assert!(
        reopened
            .native_focus_plan(&chosen, &tree(&changed_focus), true)
            .is_err()
    );
}
fn reopen(
    directory: &Dir,
    lifecycle: &Lifecycle,
    owners: &Owners,
) -> (ObservationStore, Lifecycle, Vec<Value>) {
    let mut store = ObservationStore::new(&directory.0, EPOCH, BOOT).unwrap();
    store
        .save_complete(
            &lifecycle.records(),
            &lifecycle.activation_history,
            &lifecycle.window_history,
        )
        .unwrap();
    drop(store);
    let mut store = ObservationStore::new(&directory.0, EPOCH, BOOT).unwrap();
    let saved = store.load_state();
    let mut reopened = Lifecycle::default();
    reopened.recover(EPOCH, &saved.processes);
    reopened.window_history = saved.windows;
    reopened.activation_history = saved.history;
    let current = nodes(&owners, 13);
    reopened.refresh(EPOCH, &current);
    assert_eq!(
        reopened.window_history.value(),
        lifecycle.window_history.value()
    );
    assert!(reopened.native_coverage_complete);
    (store, reopened, current)
}
fn check_replacement(reopened: &mut Lifecycle, current: &Vec<Value>, chosen: &Value) {
    let mut replacement = current.clone();
    replacement[1]["foreign_toplevel_identifier"] = json!("new-surface-same-pid-and-id");
    reopened.refresh(EPOCH, &replacement);
    assert!(
        reopened
            .native_focus_plan(&chosen, &tree(&replacement), true)
            .is_err()
    );
    let without = replacement
        .iter()
        .filter(|n| n["id"] != 12)
        .cloned()
        .collect::<Vec<_>>();
    reopened.refresh(EPOCH, &without);
    assert!(
        reopened
            .native_focus_plan(&chosen, &tree(&without), true)
            .is_err()
    );
}
#[path = "windows/ownership.rs"]
mod ownership;
