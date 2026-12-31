use super::{
    BUS, BufRead, Duration, Fixture, HashMap, Instant, OwnedValue, Proxy, Stdio, Str,
    Value, mpsc, thread,
};
pub(super) async fn wait_owner(bus: &Proxy<'_>, expected: bool) {
    let end = Instant::now() + Duration::from_secs(7);
    loop {
        let owned: bool = bus.call("NameHasOwner", &(BUS,)).await.unwrap();
        if owned == expected {
            return;
        }
        assert!(Instant::now() < end, "notification service owner timeout");
        thread::sleep(Duration::from_millis(25));
    }
}
pub(super) async fn snapshot(ui: &Proxy<'_>) -> Value {
    let raw: String = ui.call("Snapshot", &()).await.unwrap();
    serde_json::from_str(&raw).unwrap()
}
pub(super) async fn command(ui: &Proxy<'_>, value: Value) -> zbus::Result<()> {
    ui.call("Command", &(value.to_string(),)).await
}
pub(super) async fn notify(
    standard: &Proxy<'_>,
    app: &str,
    replaces: u32,
    summary: &str,
    body: &str,
    actions: &[&str],
    desktop: Option<&str>,
) -> u32 {
    let mut hints = HashMap::<String, OwnedValue>::new();
    if let Some(desktop) = desktop {
        hints.insert("desktop-entry".into(), OwnedValue::from(Str::from(desktop)));
    }
    standard
        .call(
            "Notify",
            &(
                app,
                replaces,
                "",
                summary,
                body,
                actions.to_vec(),
                hints,
                -1_i32,
            ),
        )
        .await
        .unwrap()
}
pub(super) async fn wait_policy(ui: &Proxy<'_>, app: &str, policy: &str) {
    let end = Instant::now() + Duration::from_secs(5);
    while snapshot(ui).await["policies"][app] != policy {
        assert!(Instant::now() < end, "notification policy was not applied");
        thread::sleep(Duration::from_millis(20));
    }
}
pub(super) fn watch(fixture: &Fixture, instance: &str) {
    let mut child = fixture
        .command()
        .args(["watch", "7"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let output = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let reader = thread::spawn(move || {
        for line in std::io::BufReader::new(output).lines() {
            if tx.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let first: Value =
        serde_json::from_str(&rx.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    assert_eq!(first["transport"], "7");
    assert_eq!(first["instance"], instance);
    assert!(first["revision"].as_u64().unwrap() > 0);
    let heartbeat: Value =
        serde_json::from_str(&rx.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    assert_eq!(heartbeat["transport"], "7");
    assert_eq!(heartbeat["liveness"], true);
    let _ = child.kill();
    let _ = child.wait();
    reader.join().unwrap();
}
