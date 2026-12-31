use super::*;
pub(crate) async fn missing(store: &zbus::Proxy<'_>) -> Result<()> {
    let missing: zbus::Result<(HashMap<String, Vec<String>>, OwnedValue)> =
        store.call("Lookup", &("devices", "missing")).await;
    require(
        matches!(missing, Err(zbus::Error::MethodError(ref name, _,
                    _)) if name.as_str()=="org.freedesktop.portal.Error.NotFound"),
        "Missing entry lost portal NotFound error",
    )?;
    Ok(())
}
pub(crate) fn snapshot_contents(options: &Options) -> Result<Value> {
    let initial = snapshot(&options.client)?;
    require(
        initial["available"] == true
            && initial["version"] == 2
            && initial["rows"]
                .as_array()
                .is_some_and(|rows| rows.len() == 8),
        "Initial permission rows/version changed",
    )?;
    let encoded = initial.to_string();
    for secret in [
        "private-restore-resource",
        "private-remote-resource",
        "PRIVATE_PROVIDER_METADATA_DO_NOT_EXPORT",
    ] {
        require(
            !encoded.contains(secret),
            "Private provider resource leaked into client output",
        )?;
    }
    require(
        !encoded
            .to_lowercase()
            .replace(
                initial["scope"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .as_str(),
                "",
            )
            .contains("microphone"),
        "Undeclared microphone capability appeared",
    )?;
    require(
        initial["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["appId"] == "" && item["actions"] == json!([])),
        "Unidentified app gained actions",
    )?;
    require(
        row(&initial, "Screenshots", "org.example.Unknown")?["actions"] == json!([]),
        "Unknown provider value gained actions",
    )?;

    Ok(initial)
}
pub(crate) fn unconfirmed(options: &Options, initial: &Value) -> Result<Value> {
    let camera = row(initial, "Camera", "org.example.First")?.clone();
    require(
        contains(
            &action(&options.client, &camera, "deny", false)?["error"],
            "confirmation",
        ),
        "Deny without confirmation was accepted",
    )?;
    Ok(camera)
}
pub(crate) async fn deny(options: &Options, camera: &Value, admin: &zbus::Proxy<'_>) -> Result<()> {
    let before: Value = serde_json::from_str(&admin.call::<_, _, String>("Dump", &()).await?)?;
    let changed = action(&options.client, camera, "deny", true)?;
    require(
        changed["available"] == true
            && contains(&changed["message"], "Existing capture may continue"),
        "Deny was not confirmed",
    )?;
    let after: Value = serde_json::from_str(&admin.call::<_, _, String>("Dump", &()).await?)?;
    let mut expected = before["tables"].clone();
    expected["devices"]["camera"]["org.example.First"] = json!(["no"]);
    require(
        after["tables"] == expected
            && after["calls"].as_array().and_then(|calls| calls.last())
                == Some(&json!([
                    "SetPermission",
                    "devices",
                    "camera",
                    "org.example.First",
                    ["no"]
                ])),
        "Deny changed a sibling or recorded the wrong target",
    )?;
    Ok(())
}
pub(crate) async fn changed(changes: &mut zbus::proxy::SignalStream<'_>) -> Result<()> {
    let signal = tokio::time::timeout(Duration::from_secs(2), changes.next())
        .await?
        .ok_or("Missing Changed signal")?;
    let (table, resource, deleted, data, permissions): (
        String,
        String,
        bool,
        OwnedValue,
        HashMap<String, Vec<String>>,
    ) = signal.body().deserialize()?;
    require(
        table == "devices"
            && resource == "camera"
            && !deleted
            && String::try_from(data)? == "private"
            && permissions.get("org.example.First") == Some(&vec!["no".into()]),
        "Changed signal signature or target changed",
    )?;

    Ok(())
}
