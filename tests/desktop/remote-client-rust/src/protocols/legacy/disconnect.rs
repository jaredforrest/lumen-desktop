use super::*;
pub(super) fn warning_before_loss(f: &mut Harness, target: &Path, seed: &Path) -> Result<Value> {
    f.launch_s(
        &target,
        &["--local", "--multiline", "--seed-file", &s(&seed)],
        "legacy-disconnect-local.log",
    )?;
    focus_app(f, "org.lumen.LocalTarget")?;
    chord(f, "a")?;
    chord(f, "c")?;
    focus_viewer(f)?;
    let disconnect_dialog = wait("warning before actual server loss", || {
        Ok(nodes(&f.tree()?)
            .into_iter()
            .find(|node| node["name"] == "Clipboard transfer"))
    })?;
    save(
        &f.out.join("legacy-before-disconnect-tree.json"),
        &f.tree()?,
    )?;
    Ok(disconnect_dialog)
}
pub(super) fn disconnect(
    f: &mut Harness,
    disconnect_dialog: &Value,
    viewer: &Value,
    legacy_server: usize,
) -> Result<()> {
    if f.o.scenario == "legacy-clipboard-close" {
        let dialog_id = disconnect_dialog["id"]
            .as_u64()
            .ok_or("Owned warning identity")?;
        f.ipc(&[&format!("[con_id={dialog_id}] focus")])?;
        f.keyboard
            .as_mut()
            .ok_or("Keyboard")?
            .key(&["-k", "Escape"])?;
        wait(
            "owned warning acknowledged before explicit parent close",
            || {
                Ok((!nodes(&f.tree()?)
                    .iter()
                    .any(|node| node["name"] == "Clipboard transfer"))
                .then_some(()))
            },
        )?;
        let id = viewer["id"].as_u64().ok_or("Originating viewer identity")?;
        f.ipc(&[&format!("[con_id={id}] kill")])?;
    } else {
        f.stop(legacy_server)?;
    }
    Ok(())
}
pub(super) fn after_loss(
    f: &mut Harness,
    original: &Value,
    changed_receipt: &Value,
) -> Result<Value> {
    wait("clipboard warning removed on connection loss", || {
        Ok((!nodes(&f.tree()?)
            .iter()
            .any(|node| node["name"] == "Clipboard transfer"))
        .then_some(()))
    })?;
    save(&f.out.join("legacy-after-disconnect-tree.json"), &f.tree()?)?;
    let after_disconnect = f.safe_target()?;
    ensure(
        after_disconnect["pid"] == original["pid"]
            && after_disconnect["text"] == changed_receipt["text"],
        "Disconnect warning lifecycle changed the remote document",
    )?;
    wait("one clipboard generation invalidation", || {
        Ok((f
            .log("remmina.log")
            .matches("VNC clipboard generation invalidated:")
            .count()
            == 1)
            .then_some(()))
    })?;
    Ok(after_disconnect)
}
