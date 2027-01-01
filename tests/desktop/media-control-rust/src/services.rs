use super::*;

#[path = "../../fixture-support/controls/moments.rs"]
mod moments;
pub(super) fn screenshot_moments(path: &Path, rect: [usize; 4]) -> Result<([f64; 3], [f64; 3])> {
    moments::measure(path, rect, "Invalid input pane crop")
}

pub(super) fn name_owned(connection: &BusConnection, name: &str) -> Result<bool> {
    let bus = Proxy::new(
        connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )?;
    Ok(bus.call("NameHasOwner", &(name,))?)
}
pub(super) fn control_add(connection: &BusConnection, name: &str, properties: Value) -> Result<()> {
    let control = Proxy::new(connection, CONTROL_NAME, CONTROL_PATH, CONTROL_NAME)?;
    let data = json!({"name":name,"identity":format!("Player {name}"),"properties":properties});
    control.call::<_, _, ()>("Add", &(serde_json::to_string(&data)?,))?;
    Ok(())
}
pub(super) fn control_configure(
    connection: &BusConnection,
    name: &str,
    properties: Value,
) -> Result<()> {
    let control = Proxy::new(connection, CONTROL_NAME, CONTROL_PATH, CONTROL_NAME)?;
    control.call::<_, _, ()>("Configure", &(name, serde_json::to_string(&properties)?))?;
    Ok(())
}
pub(super) fn control_remove(connection: &BusConnection, name: &str) -> Result<()> {
    let control = Proxy::new(connection, CONTROL_NAME, CONTROL_PATH, CONTROL_NAME)?;
    control.call::<_, _, ()>("Remove", &(name,))?;
    Ok(())
}
pub(super) fn control_calls(connection: &BusConnection) -> Result<Vec<Value>> {
    let control = Proxy::new(connection, CONTROL_NAME, CONTROL_PATH, CONTROL_NAME)?;
    let data: String = control.call("Calls", &())?;
    Ok(serde_json::from_str(&data)?)
}
pub(super) fn accessible(
    connection: &BusConnection,
    name: &str,
    path: &Path,
) -> Result<Option<(String, OwnedObjectPath)>> {
    use std::collections::{HashSet, VecDeque};
    let mut pending = VecDeque::from([(
        "org.a11y.atspi.Registry".to_owned(),
        OwnedObjectPath::try_from("/org/a11y/atspi/accessible/root")?,
    )]);
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    let mut found = None;
    while let Some((destination, object)) = pending.pop_front() {
        if rows.len() >= 150 {
            break;
        }
        if object.as_str() == "/org/a11y/atspi/null" {
            continue;
        }
        if !seen.insert((destination.clone(), object.clone())) {
            continue;
        }
        let properties = Proxy::new(
            connection,
            destination.as_str(),
            object.as_str(),
            "org.freedesktop.DBus.Properties",
        )?;
        let label: OwnedValue = properties.call("Get", &("org.a11y.atspi.Accessible", "Name"))?;
        let label = String::try_from(label)?;
        let item = Proxy::new(
            connection,
            destination.as_str(),
            object.as_str(),
            "org.a11y.atspi.Accessible",
        )?;
        let role: String = item.call("GetRoleName", &())?;
        rows.push(json!({"name":label,"role":role}));
        if label == name {
            found = Some((destination.clone(), object.clone()));
        }
        let children: Vec<(String, OwnedObjectPath)> = item.call("GetChildren", &())?;
        pending.extend(children);
    }
    save_json(path, &json!(rows))?;
    Ok(found)
}
