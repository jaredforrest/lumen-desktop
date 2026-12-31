use super::{OwnedValue, HashMap, Properties, Value, OwnedObjectPath, normalize};
fn property<T: TryFrom<OwnedValue>>(items: &HashMap<String, OwnedValue>, key: &str) -> Option<T> {
    items.get(key)?.try_clone().ok()?.try_into().ok()
}

pub(super) fn decode(items: &HashMap<String, OwnedValue>) -> Properties {
    Properties {
        present: property(items, "IsPresent"),
        supply: property(items, "PowerSupply"),
        kind: property(items, "Type"),
        percentage: property(items, "Percentage"),
        energy_rate: property(items, "EnergyRate"),
        state: property(items, "State"),
        full: property(items, "TimeToFull"),
        empty: property(items, "TimeToEmpty"),
    }
}

pub(super) async fn snapshot() -> Result<Value, String> {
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
    let name = "org.freedesktop.UPower";
    let owner: String = bus
        .call("GetNameOwner", &(name,))
        .await
        .map_err(|e| e.to_string())?;
    if !owner.starts_with(':') {
        return Err("No UPower owner".into());
    }
    let root = zbus::Proxy::new(
        &conn,
        owner.as_str(),
        "/org/freedesktop/UPower",
        "org.freedesktop.UPower",
    )
    .await
    .map_err(|e| e.to_string())?;
    let path: OwnedObjectPath = root
        .call("GetDisplayDevice", &())
        .await
        .map_err(|e| e.to_string())?;
    let device = zbus::Proxy::new(
        &conn,
        owner.as_str(),
        path.as_str(),
        "org.freedesktop.DBus.Properties",
    )
    .await
    .map_err(|e| e.to_string())?;
    let properties: HashMap<String, OwnedValue> = device
        .call("GetAll", &("org.freedesktop.UPower.Device",))
        .await
        .map_err(|e| e.to_string())?;
    let current: String = bus
        .call("GetNameOwner", &(name,))
        .await
        .map_err(|e| e.to_string())?;
    if current != owner {
        return Err("UPower owner changed".into());
    }
    normalize(&decode(&properties)).ok_or("Invalid UPower status".into())
}
