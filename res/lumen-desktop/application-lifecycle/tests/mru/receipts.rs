use super::*;
#[test]
fn queued_native_focus_receipts_preserve_brief_focus_with_later_tree_snapshots() {
    let mut clients = clients();
    let latest = nodes(&clients, 2);
    let mut lifecycle = Lifecycle::default();
    let mut samples = vec![diagnostic("before first refresh", &mut clients, &lifecycle)];
    lifecycle.refresh(EPOCH, &latest);
    for focused in [0, 1, 2] {
        let receipt = json!({"change":"focus","container":nodes(&clients,focused)[focused]});
        lifecycle.refresh(EPOCH, &latest);
        lifecycle.observe_focus_event(&receipt);
        samples.push(diagnostic(
            &format!("initial focus {focused}"),
            &mut clients,
            &lifecycle,
        ));
    }
    assert_eq!(
        lifecycle.activation_history.order(),
        ["app2", "app1", "app0"],
        "{samples:#?}"
    );
    // The middle application's surface can retire while its ordered focus
    // receipt is queued. Its exact still-live process retains that receipt.
    lifecycle.activation_history = History::default();
    let remaining = latest
        .iter()
        .filter(|node| node["app_id"] != "app1")
        .cloned()
        .collect::<Vec<_>>();
    samples.push(diagnostic(
        "before retired-surface refresh",
        &mut clients,
        &lifecycle,
    ));
    lifecycle.refresh(EPOCH, &remaining);
    samples.push(diagnostic(
        "after retired-surface refresh",
        &mut clients,
        &lifecycle,
    ));
    for focused in [0, 1, 2] {
        lifecycle.observe_focus_event(
            &json!({"change":"focus","container":nodes(&clients,focused)[focused]}),
        );
        samples.push(diagnostic(
            &format!("retired-surface focus {focused}"),
            &mut clients,
            &lifecycle,
        ));
    }
    assert_eq!(
        lifecycle.activation_history.order(),
        ["app2", "app1", "app0"],
        "{samples:#?}"
    );
    check_stale(&mut clients, &mut lifecycle, latest, remaining);
}
fn check_stale(
    clients: &mut Clients,
    lifecycle: &mut Lifecycle,
    latest: Vec<Value>,
    remaining: Vec<Value>,
) {
    // A queued receipt for a retired container, unrelated change, or false
    // focus flag cannot promote a different or replacement native surface.
    let mut stale = json!({"change":"focus","container":nodes(&clients,0)[0]});
    stale["container"]["id"] = json!(999);
    lifecycle.observe_focus_event(&stale);
    let other = json!({"change":"title","container":nodes(&clients,0)[0]});
    lifecycle.observe_focus_event(&other);
    let not_focused = json!({"change":"focus","container":latest[0]});
    lifecycle.observe_focus_event(&not_focused);
    assert_eq!(
        lifecycle.activation_history.order(),
        ["app2", "app1", "app0"]
    );
    let mut reused = latest.clone();
    reused[0]["pid"] = json!(clients.0[2].id());
    lifecycle.refresh(EPOCH, &reused);
    lifecycle.observe_focus_event(&json!({"change":"focus","container":nodes(&clients,0)[0]}));
    let mut replacement_receipt = reused[0].clone();
    replacement_receipt["focused"] = json!(true);
    lifecycle.observe_focus_event(&json!({"change":"focus","container":replacement_receipt}));
    assert_eq!(
        lifecycle.activation_history.order(),
        ["app2", "app1", "app0"]
    );
    let retired_receipt = json!({"change":"focus","container":nodes(&clients,1)[1]});
    clients.0[1].kill().unwrap();
    clients.0[1].wait().unwrap();
    lifecycle.prune();
    lifecycle.observe_focus_event(&retired_receipt);
    assert_eq!(lifecycle.activation_history.order(), ["app2", "app0"]);
    lifecycle.refresh("fedcba9876543210fedcba98", &remaining);
    lifecycle.observe_focus_event(&json!({"change":"focus","container":nodes(&clients,1)[1]}));
    assert!(lifecycle.activation_history.order().is_empty());
}
