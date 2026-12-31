use super::{BUS, Connection, PATH, Read, Result, StreamExt, UI, Value, json, watch};
async fn service_owner(bus: &zbus::Proxy<'_>, wait: bool) -> Result<String> {
    if !wait {
        return bus
            .call("GetNameOwner", &(BUS,))
            .await
            .map_err(|e| e.to_string());
    }
    // Subscribe before querying so acquisition between the two cannot be missed.
    let mut owners = bus
        .receive_signal("NameOwnerChanged")
        .await
        .map_err(|e| e.to_string())?;
    let current: zbus::Result<String> = bus.call("GetNameOwner", &(BUS,)).await;
    match current {
        Ok(owner) => return Ok(owner),
        Err(zbus::Error::MethodError(name, _, _))
            if name.as_str() == "org.freedesktop.DBus.Error.NameHasNoOwner" => {}
        Err(error) => return Err(error.to_string()),
    }
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while let Some(message) = owners.next().await {
            if let Ok((name, _, owner)) = message.body().deserialize::<(String, String, String)>() {
                if name == BUS && !owner.is_empty() {
                    return Ok(owner);
                }
            }
        }
        Err("Notification owner monitor closed".into())
    })
    .await
    .map_err(|_| "Notification service did not start".to_owned())?
}
pub(super) async fn client(mode: &str, args: &[String]) -> Result<()> {
    let conn = Connection::session().await.map_err(|e| e.to_string())?;
    let bus = zbus::Proxy::new(
        &conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    .map_err(|e| e.to_string())?;
    let owner = service_owner(&bus, mode == "watch").await?;
    let proxy = zbus::Proxy::new(&conn, owner.as_str(), PATH, UI)
        .await
        .map_err(|e| e.to_string())?;
    match mode {
        "dnd" => proxy
            .call::<_, _, ()>("Command", &(json!({"action":"dnd"}).to_string(),))
            .await
            .map_err(|e| e.to_string()),
        "status" | "mode" => status(mode, &proxy).await,
        "focus" => focus(args, &proxy).await,
        "watch" => watch::watch(args, &proxy, &bus, &owner).await,
        _ => Err("Unknown command".into()),
    }
}
async fn status(mode: &str, proxy: &zbus::Proxy<'_>) -> Result<()> {
    let state: String = proxy
        .call("Snapshot", &())
        .await
        .map_err(|e| e.to_string())?;
    if mode == "status" {
        println!("{state}");
    } else {
        let value: Value = serde_json::from_str(&state).map_err(|e| e.to_string())?;
        println!(
            "{}",
            if value["dnd"] == true {
                "do-not-disturb"
            } else {
                "default"
            }
        );
    }
    Ok(())
}
async fn focus(args: &[String], proxy: &zbus::Proxy<'_>) -> Result<()> {
    if args.is_empty() {
        let state: String = proxy
            .call("Snapshot", &())
            .await
            .map_err(|e| e.to_string())?;
        let value: Value = serde_json::from_str(&state).map_err(|e| e.to_string())?;
        println!("{}", value["focus"]);
        return Ok(());
    }
    let command = if args[0] == "configure" {
        if args.len() != 1 {
            return Err("Provide one profile JSON object on standard input".into());
        }
        let mut input = String::new();
        std::io::stdin()
            .take(65537)
            .read_to_string(&mut input)
            .map_err(|e| e.to_string())?;
        let profile: Value = serde_json::from_str(&input).map_err(|e| e.to_string())?;
        json!({"action":"focus","operation":"profile","profile":profile})
    } else {
        if args.len() > 2 {
            return Err("Usage: lumen-notifications focus PROFILE|off|auto [SECONDS]".into());
        }
        let profile = match args[0].as_str() {
            "auto" => Value::Null,
            "off" => json!(""),
            name => json!(name),
        };
        let seconds = if args.len() > 1 {
            args[1].parse::<u64>().map_err(|e| e.to_string())?
        } else {
            0
        };
        json!({"action":"focus","profile":profile,"seconds":seconds})
    };
    proxy
        .call::<_, _, ()>("Command", &(command.to_string(),))
        .await
        .map_err(|e| e.to_string())
}
