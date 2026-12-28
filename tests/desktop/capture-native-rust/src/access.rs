use super::*;

pub(super) fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
pub(super) fn bus(address: &str) -> Result<Connection> {
    Ok(zbus::blocking::connection::Builder::address(address)?.build()?)
}
pub(super) fn owned(connection: &Connection, name: &str) -> Result<bool> {
    let proxy = Proxy::new(
        connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )?;
    Ok(proxy.call("NameHasOwner", &(name,))?)
}
fn get_json(f: &Session, qml: &Path) -> Result<Value> {
    serde_json::from_str(&f.call(
        "quickshell",
        &["-p", &s(qml), "ipc", "call", "captureAudit", "state"],
    )?)
    .map_err(Into::into)
}
pub(super) fn state(f: &Session, qml: &Path) -> Result<Value> {
    let value = get_json(f, qml)?;
    save(&f.out.join("last-state.json"), &value)?;
    Ok(value)
}
pub(super) fn named(
    connection: &Connection,
    name: &str,
    output: &Path,
) -> Result<Option<(String, OwnedObjectPath)>> {
    let mut queue = VecDeque::from([(
        "org.a11y.atspi.Registry".to_owned(),
        OwnedObjectPath::try_from("/org/a11y/atspi/accessible/root")?,
    )]);
    let mut seen = HashSet::new();
    let mut observed = Vec::new();
    while let Some((owner, path)) = queue.pop_front() {
        if seen.len() >= 4000
            || path.as_str() == "/org/a11y/atspi/null"
            || !seen.insert((owner.clone(), path.clone()))
        {
            continue;
        }
        let record = (|| -> Result<(String, bool, Vec<(String, OwnedObjectPath)>)> {
            let properties = Proxy::new(
                connection,
                owner.as_str(),
                path.as_str(),
                "org.freedesktop.DBus.Properties",
            )?;
            let value: OwnedValue =
                properties.call("Get", &("org.a11y.atspi.Accessible", "Name"))?;
            let title = String::try_from(value)?;
            let accessible = Proxy::new(
                connection,
                owner.as_str(),
                path.as_str(),
                "org.a11y.atspi.Accessible",
            )?;
            let bits: Vec<u32> = accessible.call("GetState", &())?;
            let showing = bits.first().is_some_and(|word| word & (1 << 25) != 0);
            let children = accessible.call("GetChildren", &())?;
            Ok((title, showing, children))
        })();
        if let Ok((title, showing, children)) = record {
            observed
                .push(json!({"name":title,"showing":showing,"owner":owner,"path":path.as_str()}));
            save(
                &output.join("last-accessibility-tree.json"),
                &json!(observed),
            )?;
            if title == name && showing {
                return Ok(Some((owner, path)));
            }
            queue.extend(children);
        }
    }
    Ok(None)
}
