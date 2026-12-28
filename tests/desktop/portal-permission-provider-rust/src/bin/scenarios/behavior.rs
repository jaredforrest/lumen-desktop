use super::*;
pub(crate) async fn reset(
    options: &Options,
    camera: &Value,
    admin: &zbus::Proxy<'_>,
) -> Result<()> {
    require(
        contains(
            &action(&options.client, camera, "reset", true)?["error"],
            "changed",
        ),
        "Stale revision was accepted",
    )?;
    let fresh = row(&snapshot(&options.client)?, "Camera", "org.example.First")?.clone();
    require(
        action(&options.client, &fresh, "reset", true)?["available"] == true,
        "Reset failed",
    )?;
    let reset: Value = serde_json::from_str(&admin.call::<_, _, String>("Dump", &()).await?)?;
    require(
        reset["calls"].as_array().and_then(|calls| calls.last())
            == Some(&json!([
                "DeletePermission",
                "devices",
                "camera",
                "org.example.First"
            ])),
        "Reset reached the wrong target",
    )?;
    Ok(())
}
pub(crate) fn forget(options: &Options) -> Result<()> {
    let saved = row(
        &snapshot(&options.client)?,
        "Saved screen sharing",
        "org.example.First",
    )?
    .clone();
    let saved_id = saved["id"].clone();
    let forgotten = action(&options.client, &saved, "forget", true)?;
    require(
        forgotten["available"] == true
            && !forgotten["rows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["id"] == saved_id)
            && forgotten["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|item| item["capability"] == "Saved screen sharing")
                .count()
                == 1,
        "Forget did not remove only its saved entry",
    )?;

    Ok(())
}
pub(crate) async fn legacy(options: &Options, admin: &zbus::Proxy<'_>) -> Result<()> {
    admin
        .call::<_, _, ()>("Configure", &(1u32, false, ""))
        .await?;
    let v1 = snapshot(&options.client)?;
    require(
        !row(&v1, "Saved remote desktop", "org.example.Second")?["actions"]
            .as_array()
            .unwrap()
            .contains(&json!("forget")),
        "Version 1 gained deletion",
    )?;
    admin
        .call::<_, _, ()>("Configure", &(2u32, true, ""))
        .await?;
    let screenshot = row(
        &snapshot(&options.client)?,
        "Screenshots",
        "org.example.First",
    )?
    .clone();
    require(
        contains(
            &action(&options.client, &screenshot, "deny", true)?["error"],
            "did not confirm",
        ),
        "Ignored provider write looked successful",
    )?;
    Ok(())
}
pub(crate) async fn coverage(options: &Options, admin: &zbus::Proxy<'_>) -> Result<()> {
    admin
        .call::<_, _, ()>("Configure", &(2u32, false, "screenshot"))
        .await?;
    let partial = snapshot(&options.client)?;
    require(
        partial["available"] == true
            && partial["coverage"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["state"] == "unavailable")
            && !partial["rows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["capability"] == "Screenshots"),
        "Blocked table did not fail partially",
    )?;
    admin
        .call::<_, _, ()>("Configure", &(2u32, false, ""))
        .await?;
    require(
        snapshot(&options.client)?["available"] == true,
        "Provider did not recover after unblock",
    )?;
    let raw = client_raw(&options.client, &json!({"action":"list"}))?;
    require(
        serde_json::from_str::<Value>(&raw)?["available"] == true
            && !raw.contains("private-restore-resource"),
        "CLI leaked private resource",
    )?;

    Ok(())
}
pub(crate) fn restart(options: &Options, provider: &mut Provider, root: &Path) -> Result<()> {
    let stale = row(
        &snapshot(&options.client)?,
        "Screenshots",
        "org.example.First",
    )?
    .clone();
    provider.stop()?;
    fs::remove_file(root.join("ready"))?;
    *provider = Provider::start(&options.provider, root)?;
    require(
        contains(
            &action(&options.client, &stale, "deny", true)?["error"],
            "changed",
        ),
        "Old owner revision was accepted",
    )?;
    provider.stop()?;
    let unavailable = snapshot(&options.client)?;
    require(
        unavailable["available"] == false
            && contains(&unavailable["error"], "unavailable")
            && unavailable["rows"] == json!([]),
        "Missing provider did not fail closed",
    )?;
    Ok(())
}
