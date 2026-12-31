use super::*;
#[test]
fn unsupported_projection_does_not_poison_unrelated_inventory() {
    let ordinary = json!({"id":1,"foreign_toplevel_identifier":"ordinary","shell":"xdg_shell","pid":1,
            "app_id":"ordinary"});
    let mut suspended = ordinary.clone();
    suspended["id"] = json!(2);
    suspended["foreign_toplevel_identifier"] = json!("suspended");
    suspended["lumen_all_desktops"] = json!({"version":1,"enabled":true,"supported":false,"reason":"suspended",
            "revision":"1","projected":false,"origin_workspace":null,"origin_output":null,"effective_workspace":null,
            "effective_output":null});
    let mut inventory = Inventory::default();
    inventory.refresh(&[ordinary.clone(), suspended.clone()]);
    assert_eq!(inventory.views.as_ref().unwrap().len(), 2);
    assert_eq!(
        lumen_window_policy::projection::workspace(&ordinary, "current").unwrap(),
        "current"
    );
    assert!(lumen_window_policy::projection::workspace(&suspended, "origin").is_err());
    suspended["lumen_all_desktops"]["revision"] = json!("01");
    assert!(view(&suspended).is_err());
}
#[test]
fn projection_and_workspace_events_invalidate_without_mru_focus() {
    let inventory = Inventory::default();
    let initial = inventory.state.borrow().value;
    inventory.observe_event(&json!({"change":"focus"}));
    assert_eq!(inventory.state.borrow().value, initial);
    inventory.observe_event(&json!({"change":"lumen_projection"}));
    assert_eq!(inventory.state.borrow().value, initial + 1);
    inventory.observe_scope_event();
    assert_eq!(inventory.state.borrow().value, initial + 2);
}
#[test]
fn revision_exhaustion_never_wraps_or_revives() {
    let inventory = Inventory::default();
    inventory.state.borrow_mut().value = MAX_REVISION;
    inventory.observe_event(&json!({"change":"new"}));
    assert!(!inventory.state.borrow().valid);
    assert_eq!(inventory.state.borrow().value, MAX_REVISION);
    inventory.observe_event(&json!({"change":"close"}));
    assert!(!inventory.state.borrow().valid);
}
