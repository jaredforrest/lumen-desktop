use super::{Result, Duration, eligible_name, PATH, HashMap, OwnedValue, PLAYER, capable, playing};
pub(super) async fn candidates(
    connection: &zbus::Connection,
    action: &str,
) -> Result<Vec<(bool, String, String)>> {
    let bus = zbus::Proxy::new(
        connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    .map_err(|e| e.to_string())?;
    let mut names: Vec<String> =
        tokio::time::timeout(Duration::from_secs(2), bus.call("ListNames", &()))
            .await
            .map_err(|_| "Media session lookup timed out")?
            .map_err(|e| e.to_string())?;
    names.sort();
    let mut candidates = Vec::new();
    for name in names {
        if !eligible_name(&name) {
            continue;
        }
        let owner: String =
            match tokio::time::timeout(Duration::from_secs(2), bus.call("GetNameOwner", &(&name,)))
                .await
            {
                Ok(Ok(value)) => value,
                _ => continue,
            };
        let properties = zbus::Proxy::new(
            connection,
            owner.as_str(),
            PATH,
            "org.freedesktop.DBus.Properties",
        )
        .await
        .map_err(|e| e.to_string())?;
        let values: HashMap<String, OwnedValue> = match tokio::time::timeout(
            Duration::from_secs(2),
            properties.call("GetAll", &(PLAYER,)),
        )
        .await
        {
            Ok(Ok(value)) => value,
            _ => continue,
        };
        if capable(&values, action) {
            candidates.push((!playing(&values), name, owner));
        }
    }
    candidates.sort();
    Ok(candidates)
}
