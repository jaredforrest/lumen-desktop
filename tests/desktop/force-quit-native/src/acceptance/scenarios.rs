use super::*;
pub(super) fn bystander(
    root: &Path,
    envs: &Environment,
    options: &Options,
) -> Result<(Managed, PathBuf, Value)> {
    let (bystander, bystander_state) = launch_client(
        &root,
        &envs,
        "bystander",
        "org.example.DirtyBystander",
        "Dirty bystander",
    )?;
    let bystander_node = wait("native bystander", || {
        mapped(&envs, &options.sway, bystander.id())
    })?;
    wait("bystander heartbeat", || {
        Ok(client_state(&bystander_state)
            .ok()
            .filter(|v| v["ticks"].as_u64().is_some_and(|n| n > 1))
            .map(|_| ()))
    })?;
    Ok((bystander, bystander_state, bystander_node))
}
pub(super) fn target(
    root: &Path,
    envs: &Environment,
    options: &Options,
) -> Result<(Managed, PathBuf, Value)> {
    let (target, target_state) = launch_client(
        &root,
        &envs,
        "target",
        "org.example.HungDocument",
        "Hung document",
    )?;
    let target_node = wait("native target", || {
        mapped(&envs, &options.sway, target.id())
    })?;
    wait("target heartbeat", || {
        Ok(client_state(&target_state)
            .ok()
            .filter(|v| v["ticks"].as_u64().is_some_and(|n| n > 1))
            .map(|_| ()))
    })?;
    unsafe {
        libc::kill(target.id() as i32, libc::SIGSTOP);
    }
    Ok((target, target_state, target_node))
}
pub(super) fn cancel(
    Session {
        root,
        envs,
        options,
        qml,
    }: Session<'_>,
    target_node: &Value,
    target: &mut Managed,
    keyboard: &mut Keyboard,
) -> Result<()> {
    open(&qml, &envs, &target_node)?;
    keyboard.special("Escape")?;
    if let Err(error) = wait("Escape cancellation", || {
        Ok((state(&qml, &envs)?["visible"] == false).then_some(()))
    }) {
        fs::write(
            root.join("escape-failure-state.json"),
            serde_json::to_vec_pretty(&state(&qml, &envs)?)?,
        )?;
        fs::write(
            root.join("escape-failure-tree.json"),
            serde_json::to_vec_pretty(&tree(&envs, &options.sway)?)?,
        )?;
        call(
            Path::new("grim"),
            &[s(&root.join("escape-failure.png"))?],
            &envs,
        )?;
        return Err(error);
    }
    truth(target.try_wait()?.is_none(), "Cancel terminated target")?;
    Ok(())
}
pub(super) fn terminate(
    envs: &Environment,
    options: &Options,
    qml: &Path,
    (target_node, target): (&Value, &mut Managed),
    keyboard: &mut Keyboard,
) -> Result<()> {
    open(&qml, &envs, &target_node)?;
    confirm(&qml, &envs, keyboard)?;
    wait("confirmed target termination", || {
        Ok(target
            .try_wait()?
            .and_then(|status| (status.signal() == Some(libc::SIGKILL)).then_some(())))
    })?;
    wait("target window removal", || {
        Ok(mapped(&envs, &options.sway, target.id())?
            .is_none()
            .then_some(()))
    })?;
    Ok(())
}
