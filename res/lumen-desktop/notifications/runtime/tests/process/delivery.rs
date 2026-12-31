use super::{
    Duration, Fixture, LockPeer, Proxy, StreamExt, Value, command, fs, json, notify,
    snapshot, thread,
};
pub(super) async fn check(
    fixture: &Fixture,
    standard: &Proxy<'_>,
    ui: &Proxy<'_>,
    peer: &mut Option<LockPeer>,
) {
    let id = notify(
        &standard,
        "Fixture",
        0,
        "Private subject",
        "Private body",
        &["open", "Open"],
        None,
    )
    .await;
    let state = snapshot(&ui).await;
    assert_eq!(state["rows"][0]["id"], id);
    assert_eq!(state["rows"][0]["summary"], "Notification");
    assert_eq!(state["rows"][0]["body"], "");
    assert!(
        fs::read_to_string(fixture.root.join("state/history.json"))
            .unwrap()
            .contains("Private body")
    );
    *peer = Some(LockPeer::new(fixture.root.join("ipc.sock")));
    fixture.set_preview("when_unlocked");
    thread::sleep(Duration::from_millis(1100));
    let visible = snapshot(&ui).await;
    assert_eq!(visible["lock"], json!({"known":true,"locked":false}));
    assert_eq!(visible["rows"][0]["summary"], "Private subject");
    replacement(fixture, standard, ui).await;
    let authority = peer.as_ref().unwrap();
    authority.set(true, 1);
    let hidden = snapshot(&ui).await;
    assert_eq!(hidden["rows"][0]["summary"], "Notification");
    assert_eq!(hidden["previewsVisible"], false);
    authority.set(false, 0);
    assert_eq!(
        snapshot(&ui).await["lock"],
        json!({"known":false,"locked":true})
    );
    let retired = fixture.root.join("retired.sock");
    fs::rename(fixture.root.join("ipc.sock"), &retired).unwrap();
    drop(peer.take());
    *peer = Some(LockPeer::new(fixture.root.join("ipc.sock")));
    peer.as_ref().unwrap().set(true, 0);
    thread::sleep(Duration::from_millis(1100));
    assert_eq!(
        snapshot(&ui).await["lock"],
        json!({"known":true,"locked":true})
    );
    drop(peer.take());
    fs::remove_file(retired).unwrap();
}
async fn replacement(fixture: &Fixture, standard: &Proxy<'_>, ui: &Proxy<'_>) {
    let (replacement, first, current) = replace(standard, ui).await;
    assert_ne!(first, current);
    command(
        &ui,
        json!({"action":"invoke","id":replacement,"key":"open","delivery":first}),
    )
    .await
    .unwrap();
    assert_eq!(snapshot(&ui).await["rows"][0]["active"], true);
    let mut signals = standard.receive_all_signals().await.unwrap();
    command(
        &ui,
        json!({"action":"invoke","id":replacement,"key":"open","delivery":current}),
    )
    .await
    .unwrap();
    let action = tokio::time::timeout(Duration::from_secs(2), signals.next())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        action.header().member().unwrap().as_str(),
        "ActionInvoked",
        "Closing first discards Electron's click handler"
    );
    assert_eq!(
        action.body().deserialize::<(u32, String)>().unwrap(),
        (replacement, "open".into())
    );
    let closed = tokio::time::timeout(Duration::from_secs(2), signals.next())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        closed.header().member().unwrap().as_str(),
        "NotificationClosed"
    );
    assert_eq!(
        closed.body().deserialize::<(u32, u32)>().unwrap(),
        (replacement, 2)
    );
    assert!(
        !snapshot(&ui).await["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["id"] == replacement)
    );
    assert!(
        !fs::read_to_string(fixture.root.join("state/history.json"))
            .unwrap()
            .contains("delivery")
    );
}
async fn replace(standard: &Proxy<'_>, ui: &Proxy<'_>) -> (u32, Value, Value) {
    let replacement = notify(
        &standard,
        "Fixture",
        0,
        "First delivery",
        "Body",
        &["open", "Open"],
        None,
    )
    .await;
    let first = snapshot(&ui).await["rows"][0]["delivery"].clone();
    notify(
        &standard,
        "Fixture",
        replacement,
        "Replacement delivery",
        "Body",
        &["open", "Open again"],
        None,
    )
    .await;
    let current = snapshot(&ui).await["rows"][0]["delivery"].clone();
    (replacement, first, current)
}
