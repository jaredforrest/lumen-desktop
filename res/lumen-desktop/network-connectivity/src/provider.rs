use super::{json, HashMap, OwnedValue, Value, OwnedObjectPath, normalize, field};
async fn get_all(
    conn: &zbus::Connection,
    owner: &str,
    path: &str,
    interface: &str,
) -> Result<HashMap<String, OwnedValue>, String> {
    let proxy = zbus::Proxy::new(conn, owner, path, "org.freedesktop.DBus.Properties")
        .await
        .map_err(|e| e.to_string())?;
    proxy
        .call("GetAll", &(interface,))
        .await
        .map_err(|e| e.to_string())
}

pub(super) async fn report(interface: Option<&str>) -> Result<Option<Value>, String> {
    let conn = zbus::Connection::system()
        .await
        .map_err(|e| e.to_string())?;
    let bus = zbus::Proxy::new(
        &conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    .map_err(|e| e.to_string())?;
    let service = "org.freedesktop.NetworkManager";
    let owner: String = bus
        .call("GetNameOwner", &(service,))
        .await
        .map_err(|e| e.to_string())?;
    if !owner.starts_with(':') {
        return Ok(None);
    }
    let manager = get_all(&conn, &owner, "/org/freedesktop/NetworkManager", service).await?;
    let proxy = zbus::Proxy::new(
        &conn,
        owner.as_str(),
        "/org/freedesktop/NetworkManager",
        service,
    )
    .await
    .map_err(|e| e.to_string())?;
    let paths: Vec<OwnedObjectPath> = proxy
        .call("GetDevices", &())
        .await
        .map_err(|e| e.to_string())?;
    if paths.len() > 128 {
        return Ok(None);
    }
    let mut candidates = wireless_devices(&conn, &owner, paths, interface).await?;
    if candidates.len() != 1 {
        return Ok(None);
    }
    let (name, device) = candidates.pop().unwrap();
    let Some(mut normalized) = normalize(&manager, &device) else {
        return Ok(None);
    };
    let current: String = bus
        .call("GetNameOwner", &(service,))
        .await
        .map_err(|e| e.to_string())?;
    if current != owner {
        return Ok(None);
    }
    normalized["interface"] = json!(name);
    normalized["source"] = json!("network-manager");
    Ok(Some(normalized))
}

async fn wireless_devices(
    conn: &zbus::Connection,
    owner: &str,
    paths: Vec<OwnedObjectPath>,
    interface: Option<&str>,
) -> Result<Vec<(String, HashMap<String, OwnedValue>)>, String> {
    let mut candidates = Vec::new();
    for path in paths {
        let device = get_all(
            conn,
            owner,
            path.as_str(),
            "org.freedesktop.NetworkManager.Device",
        )
        .await?;
        if field::<u32>(&device, "DeviceType") != Some(2) {
            continue;
        }
        let Some(name) = field::<String>(&device, "Interface") else {
            continue;
        };
        if interface.is_some_and(|expected| expected != name) {
            continue;
        }
        candidates.push((name, device));
    }
    Ok(candidates)
}
