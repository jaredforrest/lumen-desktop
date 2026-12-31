use super::*;
fn fixture() -> (Value, Vec<Value>) {
    let rect = json!({"x":0,"y":0,"width":800,"height":600});
    let tree = json!({"type":"root","nodes":[{"type":"output","name":"TEST-1",
                "nodes":[{"type":"workspace","id":3,"name":"__i3_scratch",
                "floating_nodes":[{"id":7,"type":"con","app_id":"org.example.Editor","name":"PRIVATE DOCUMENT",
                "focused":true,"rect":rect,"border":"csd","nodes":[],"floating_nodes":[]}]}]}]});
    let outputs =
        vec![json!({"name":"TEST-1","active":true,"focused":true,"rect":rect,"scale":1.5})];
    (tree, outputs)
}
#[test]
fn snapshot_redacts_titles_and_keeps_unknown_state() {
    let (mut tree, outputs) = fixture();
    let report = snapshot(&tree, &outputs, "fixture").unwrap();
    let window = &report["windows"][0];
    assert_eq!(window["app_hint"], "org.example.Editor");
    assert_eq!(window["minimised"], Value::Null);
    assert_eq!(window["app_hidden"], Value::Null);
    assert_eq!(window["frame_owner"], "client");
    assert!(!report.to_string().contains("PRIVATE DOCUMENT"));
    tree["nodes"][0]["nodes"][0]["floating_nodes"][0]["lumen_state"] = json!({"minimised":false,"filled":true,
            "zoomed":true,"preferred_zoom":true,"desktop_hidden":true});
    let report = snapshot(&tree, &outputs, "fixture").unwrap();
    assert_eq!(report["windows"][0]["placement"], "zoomed");
    assert_eq!(report["windows"][0]["desktop_hidden"], true);
    tree["nodes"][0]["nodes"][0]["floating_nodes"][0]["lumen_state"]["filled"] = json!(false);
    assert!(snapshot(&tree, &outputs, "fixture").is_err());
    tree["nodes"][0]["nodes"][0]["floating_nodes"][0]["lumen_state"]["filled"] = json!(true);
    tree["nodes"][0]["nodes"][0]["floating_nodes"][0]["fullscreen_mode"] = json!(true);
    assert!(snapshot(&tree, &outputs, "fixture").is_err());
}
#[test]
fn duplicate_focus_workspace_and_invalid_pair_are_rejected() {
    let (mut tree, outputs) = fixture();
    let other = tree["nodes"][0]["nodes"][0]["floating_nodes"][0].clone();
    tree["nodes"][0]["nodes"][0]["floating_nodes"]
        .as_array_mut()
        .unwrap()
        .push(other);
    assert!(snapshot(&tree, &outputs, "fixture").is_err());
    tree["nodes"][0]["nodes"][0]["floating_nodes"][1]["id"] = json!(8);
    assert!(snapshot(&tree, &outputs, "fixture").is_err());
    tree["nodes"][0]["nodes"][0]["floating_nodes"][1]["focused"] = json!(false);
    tree["nodes"][0]["nodes"][0]["floating_nodes"][0]["lumen_pair"] = json!({"version":1,"eligible":true,
            "survivor":false,"id":9,"partner":8,"side":"left","ratio":0.5});
    tree["nodes"][0]["nodes"][0]["floating_nodes"][1]["lumen_pair"] = json!({"version":1,"eligible":true,
            "survivor":false,"id":9,"partner":7,"side":"right","ratio":0.5});
    assert_eq!(
        snapshot(&tree, &outputs, "fixture").unwrap()["windows"][0]["placement"],
        "paired"
    );
    tree["nodes"][0]["nodes"][0]["floating_nodes"][1]["lumen_pair"]["ratio"] = json!(0.7);
    assert!(snapshot(&tree, &outputs, "fixture").is_err());
}
#[test]
fn contexts_use_parent_graph_and_adapter_authority() {
    let windows = vec![
        json!({"id":1,"app_hint":"org.example.Editor","parent":null,"modal":false}),
        json!({"id":2,"app_hint":null,"parent":1,"modal":true}),
    ];
    let result = contexts(&windows, None).unwrap();
    assert_eq!(result["2"]["application_hint"], "org.example.Editor");
    assert_eq!(result["2"]["context_window"], 1);
    assert_eq!(activation_target(&windows, &json!(1)).unwrap(), 2);
    let adapted = contexts(&windows, Some(&json!({"org.example.Editor":1}))).unwrap();
    assert_eq!(adapted["2"]["main_window"], 1);
    let mut ambiguous = windows;
    ambiguous.push(json!({"id":3,"parent":1,"modal":true}));
    assert!(activation_target(&ambiguous, &json!(1)).is_err());
}
