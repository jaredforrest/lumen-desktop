//! Actual process witnesses and bounded preview inventory acceptance.
use lumen_application_lifecycle::{
    Lifecycle,
    inventory::{MAX_VIEWS, valid_witness},
};
use serde_json::{Value, json};
use std::process::{Child, Command};
const EPOCH: &str = "0123456789abcdef01234567";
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
fn node(id: i64, pid: u32, app: &str) -> Value {
    json!({"id":id,"pid":pid,"app_id":app,"shell":"xdg_shell","window":null,
            "foreign_toplevel_identifier":format!("surface-{id}"),"focused":id==1,"lumen_relationships":{
                "version":1,"parent_supported":true,"parent":null,"modal":null}})
}
fn native(owners: &Owners) -> Vec<Value> {
    vec![
        node(1, owners.0[0].id(), "app.a"),
        node(2, owners.0[1].id(), "app.b"),
    ]
}
fn snapshot(lifecycle: &Lifecycle) -> Value {
    lifecycle
        .native_observation()
        .expect("complete immutable native observation")
}
fn legacy(id: i64, pid: u32) -> Value {
    json!({"id":id,"pid":pid,"app_id":null,"shell":"xwayland","window":1000+id,
            "foreign_toplevel_identifier":format!("legacy-{id}"),"focused":false,
            "window_properties":{"class":"Legacy","instance":"legacy","window_role":"dialog","transient_for":null},
            "lumen_relationships":{"version":1,"parent_supported":false,"parent":null,"modal":null}})
}
#[test]
fn one_snapshot_includes_unsupported_and_owned_managed_views() {
    let owners = owners();
    let mut nodes = native(&owners);
    nodes.push(legacy(3, owners.0[0].id()));
    nodes.push(node(4, std::process::id(), "org.quickshell"));
    let mut lifecycle = Lifecycle::default();
    lifecycle.bind_shell_owner(std::process::id());
    lifecycle.refresh(EPOCH, &nodes);
    let observed = snapshot(&lifecycle);
    assert!(valid_witness(&observed["inventoryWitness"]));
    assert_eq!(observed["inventoryWitness"]["count"], 4);
    assert_eq!(observed["captures"].as_array().unwrap().len(), 2);
    assert_eq!(observed["source"]["conId"], 1);
    assert!(!lifecycle.native_coverage_complete(&nodes));
    for capture in observed["captures"].as_array().unwrap() {
        assert_eq!(capture.as_object().unwrap().len(), 6);
        assert_eq!(capture["epoch"], observed["epoch"]);
    }
    assert!(
        lifecycle
            .require_inventory(&observed["inventoryWitness"])
            .is_ok()
    );
}
#[test]
fn presentation_geometry_focus_and_reordering_are_not_membership() {
    let owners = owners();
    let mut nodes = native(&owners);
    let mut lifecycle = Lifecycle::default();
    lifecycle.refresh(EPOCH, &nodes);
    let old = snapshot(&lifecycle);
    nodes[0]["name"] = json!("a different mutable caption");
    nodes[0]["title"] = json!("another caption");
    nodes[0]["rect"] = json!({"width":900});
    nodes[0]["focused"] = json!(false);
    nodes[1]["focused"] = json!(true);
    nodes.reverse();
    lifecycle.refresh(EPOCH, &nodes);
    lifecycle.observe_focus(&nodes);
    let current = snapshot(&lifecycle);
    assert_eq!(old["inventoryWitness"], current["inventoryWitness"]);
    assert_ne!(old["source"], current["source"]);
    assert!(
        lifecycle
            .require_inventory(&old["inventoryWitness"])
            .is_ok()
    );
    assert!(!lifecycle.source_focus_matches(&old["source"]));
}
#[test]
fn observed_membership_aba_never_recovers_the_old_revision() {
    let owners = owners();
    let original = native(&owners);
    let mut lifecycle = Lifecycle::default();
    lifecycle.refresh(EPOCH, &original);
    let old = snapshot(&lifecycle);
    let mut changed = original.clone();
    changed.push(legacy(3, owners.0[1].id()));
    lifecycle.refresh(EPOCH, &changed);
    assert!(
        lifecycle
            .require_inventory(&old["inventoryWitness"])
            .is_err()
    );
    lifecycle.refresh(EPOCH, &original);
    let current = snapshot(&lifecycle);
    assert_eq!(
        old["inventoryWitness"]["digest"],
        current["inventoryWitness"]["digest"]
    );
    assert_ne!(
        old["inventoryWitness"]["revision"],
        current["inventoryWitness"]["revision"]
    );
    assert!(
        lifecycle
            .require_inventory(&old["inventoryWitness"])
            .is_err()
    );
}
#[test]
fn relevant_event_invalidates_even_when_the_next_sample_is_identical() {
    let owners = owners();
    let nodes = native(&owners);
    let mut lifecycle = Lifecycle::default();
    lifecycle.refresh(EPOCH, &nodes);
    let old = snapshot(&lifecycle);
    for change in ["focus", "title", "move"] {
        lifecycle.inventory.observe_event(&json!({"change":change}));
    }
    assert_eq!(
        old["inventoryWitness"],
        snapshot(&lifecycle)["inventoryWitness"]
    );
    for change in ["new", "close", "app_id", "lumen_relationships"] {
        lifecycle.inventory.observe_event(&json!({"change":change}));
        lifecycle.refresh(EPOCH, &nodes);
        assert!(
            lifecycle
                .require_inventory(&old["inventoryWitness"])
                .is_err()
        );
    }
}
#[path = "inventory/scope.rs"]
mod scope;
