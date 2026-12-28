use super::*;
fn nonview_fullscreen_tree() -> Value {
    let mut tree = tree();
    let leaf = tree["nodes"][0]["nodes"][0]["nodes"][0].clone();
    tree["nodes"][0]["nodes"][0]["nodes"][0] =
        json!({"id":9,"type":"con","fullscreen_mode":1,"nodes":[leaf]});
    assert_eq!(
        tree["nodes"][0]["nodes"][0]["nodes"][0]["nodes"][0]["fullscreen_mode"],
        0
    );
    tree
}
#[test]
fn workspace_fullscreen_label_is_not_a_container_fullscreen_ancestor() {
    let mut tree = tree();
    tree["nodes"][0]["nodes"][0]["fullscreen_mode"] = json!(1);
    assert!(source(&tree, &json!(8)).is_ok());
    assert!(
        destination(
            &tree,
            &json!({"logicalId":"desktop-one","id":4,"name":"one","output":"HEADLESS-1"})
        )
        .is_ok()
    );
}
#[test]
fn nonview_fullscreen_ancestor_does_not_offer_source() {
    assert!(source(&nonview_fullscreen_tree(), &json!(8)).is_err());
}
#[test]
fn nonview_fullscreen_target_does_not_offer_destination() {
    assert!(
        destination(
            &nonview_fullscreen_tree(),
            &json!({"logicalId":"desktop-one","id":4,"name":"one","output":"HEADLESS-1"})
        )
        .is_err()
    );
}
