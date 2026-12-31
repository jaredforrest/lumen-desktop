use super::{
    AsyncBufReadExt, BufReader, Command, Connection, Duration, MENU, MatchRule, MessageStream,
    Runtime, Stdio, StreamExt, Type, Value,
};
async fn watch_changes(runtime: &Runtime, stdout: tokio::process::ChildStdout) {
    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if let Ok(value) = serde_json::from_str::<Value>(&line) {
            if ["focus", "close", "new", "title", "move", "empty", "init"]
                .contains(&value["change"].as_str().unwrap_or(""))
            {
                runtime.queue_refresh();
            }
        }
    }
}
pub(super) async fn watch_sway(runtime: Runtime) {
    loop {
        let child = Command::new("swaymsg")
            .args(["-m", "-r", "-t", "subscribe", "[\"window\",\"workspace\"]"])
            .stdout(Stdio::piped())
            .spawn();
        if let Ok(mut child) = child {
            if let Some(stdout) = child.stdout.take() {
                watch_changes(&runtime, stdout).await;
            }
            let _ = child.wait().await;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}
pub(super) async fn watch_bus(conn: Connection, runtime: Runtime) {
    if let Ok(bus) = zbus::Proxy::new(
        &conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    {
        if let Ok(mut owners) = bus.receive_signal("NameOwnerChanged").await {
            let conn = conn.clone();
            let runtime = runtime.clone();
            tokio::spawn(async move {
                while let Some(message) = owners.next().await {
                    if let Ok((name, old, new)) =
                        message.body().deserialize::<(String, String, String)>()
                    {
                        runtime.owner_changed(&conn, &name, &old, &new).await;
                    }
                }
            });
        }
    }
    if let Ok(rule) = MatchRule::builder().msg_type(Type::Signal).interface(MENU) {
        if let Ok(mut changes) = MessageStream::for_match_rule(rule.build(), &conn, Some(64)).await
        {
            while let Some(message) = changes.next().await {
                if message.is_ok() {
                    runtime.queue_refresh();
                }
            }
        }
    }
}
