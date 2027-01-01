use super::*;
pub(super) fn replace(
    root: &Path,
    envs: &Environment,
    options: &Options,
    qml: &Path,
) -> Result<(Managed, PathBuf, Managed, PathBuf, Value)> {
    let (mut retired, retired_state) = launch_client(
        &root,
        &envs,
        "retired",
        "org.example.HungDocument",
        "Hung document",
    )?;
    let retired_node = wait("retired client window", || {
        mapped(&envs, &options.sway, retired.id())
    })?;
    open(&qml, &envs, &retired_node)?;
    unsafe {
        libc::kill(retired.id() as i32, libc::SIGKILL);
    }
    retired.wait()?;
    wait("retired window gone", || {
        Ok(mapped(&envs, &options.sway, retired.id())?
            .is_none()
            .then_some(()))
    })?;
    let (replacement, replacement_state) = launch_client(
        &root,
        &envs,
        "replacement",
        "org.example.HungDocument",
        "Hung document",
    )?;
    let replacement_node = wait("same-title replacement", || {
        mapped(&envs, &options.sway, replacement.id())
    })?;
    truth(
        replacement_node["id"] != retired_node["id"] && replacement.id() != retired.id(),
        "Replacement identity reused",
    )?;
    Ok((
        retired,
        retired_state,
        replacement,
        replacement_state,
        replacement_node,
    ))
}
pub(super) fn stale(
    qml: &Path,
    envs: &Environment,
    root: &Path,
    keyboard: &mut Keyboard,
) -> Result<()> {
    confirm(&qml, &envs, keyboard)?;
    wait("stale confirmation error and Close focus", || {
        let value = state(&qml, &envs)?;
        Ok((value["phase"] == "error" && value["focus"] == "Close").then_some(()))
    })?;
    let error_state = state(&qml, &envs)?;
    truth(
        error_state["scale"] == 1.5,
        "Error decision did not retain 150 percent text scale",
    )?;
    let labels = error_state["labels"]
        .as_array()
        .ok_or("Error labels missing")?;
    truth(
        labels.iter().any(|row| {
            row["text"]
                .as_str()
                .is_some_and(|text| text.starts_with("Force Quit Disposable document"))
                && row["size"] == 26
                && row["height"].as_f64().unwrap_or(0.) + 1.
                    >= row["implicitHeight"].as_f64().unwrap_or(0.)
        }),
        "Scaled native Force Quit heading is clipped or wrong",
    )?;
    truth(
        labels.iter().any(|row| {
            row["text"] == error_state["error"]
                && row["size"] == 20
                && row["width"].as_f64().unwrap_or(0.) > 0.
        }),
        "Scaled native Force Quit error text missing",
    )?;
    call(
        Path::new("grim"),
        &[s(&root.join("force-quit-error-150.png"))?],
        &envs,
    )?;
    Ok(())
}
pub(super) fn mixed(
    broker: &Path,
    envs: &Environment,
    replacement_node: &Value,
    bystander_node: &Value,
) -> Result<()> {
    let selection = json!([{"appId":replacement_node["app_id"],"title":replacement_node["name"]},
            {"appId":bystander_node["app_id"],"title":bystander_node["name"]}]);
    let outcome = Command::new(&broker)
        .args(["--request-id", "mixed", "prepare", &selection.to_string()])
        .envs(envs)
        .output()?;
    let response: Value = serde_json::from_slice(&outcome.stdout)?;
    truth(
        !outcome.status.success()
            && response["error"]
                .as_str()
                .is_some_and(|v| v.contains("one application")),
        "Mixed application selection was accepted",
    )?;
    Ok(())
}
pub(super) fn finish(
    root: &Path,
    StatePaths {
        target_state,
        retired_state,
        bystander_state,
    }: StatePaths<'_>,
    replacement: &mut Managed,
    bystander: &mut Managed,
) -> Result<()> {
    fs::write(
        root.join("result.json"),
        serde_json::to_vec_pretty(&json!({"passed":true,"checks":[
            "Escape preserves stopped target", "Tab and Space terminate exact pidfd target",
                "same-title replacement rejected", "150 percent native error text and focused Return close",
                "mixed selection refused"],
            "target":target_state,"retired":retired_state,"bystander":bystander_state}))?,
    )?;
    for child in [replacement, bystander] {
        if child.try_wait()?.is_none() {
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGTERM);
            }
        }
        child.wait()?;
    }
    println!("PASS production Force Quit broker and confirmation lifecycle");
    Ok(())
}
pub(super) fn check_replacement(
    Session {
        root,
        envs,
        options,
        qml,
    }: Session<'_>,
    keyboard: &mut Keyboard,
    Bystander {
        bystander_state,
        bystander,
        bystander_node,
    }: Bystander<'_>,
    broker: &Path,
) -> Result<(Managed, PathBuf, Managed)> {
    let (_retired, retired_state, mut replacement, replacement_state, replacement_node) =
        replace(&root, &envs, &options, &qml)?;
    stale(&qml, &envs, &root, keyboard)?;
    dismiss(
        (&replacement_state, &mut replacement),
        (&bystander_state, bystander),
        keyboard,
        &qml,
        &envs,
    )?;
    bystander_live(
        (&bystander_state, bystander),
        &bystander_node,
        &envs,
        &options.sway,
        keyboard,
    )?;
    mixed(&broker, &envs, &replacement_node, &bystander_node)?;
    live(&replacement_state, &mut replacement)?;
    bystander_live(
        (&bystander_state, bystander),
        &bystander_node,
        &envs,
        &options.sway,
        keyboard,
    )?;
    Ok((_retired, retired_state, replacement))
}
