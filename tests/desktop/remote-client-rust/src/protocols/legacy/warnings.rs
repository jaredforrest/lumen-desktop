use super::*;
pub(super) fn warning(f: &mut Harness) -> Result<Value> {
    let warning = wait("explicit unsupported legacy text warning", || {
        save(
            &f.out.join("legacy-unsupported-local-receipt.json"),
            &f.target_named("org.lumen.LocalTarget")?,
        )?;
        save(&f.out.join("legacy-warning-tree.json"), &f.tree()?)?;
        let semantics = f.semantics()?;
        save(
            &f.out.join("legacy-warning-semantics.json"),
            &json!(semantics),
        )?;
        Ok(semantics.into_iter().find(|row| {
            row["name"]
                .as_str()
                .unwrap_or("")
                .contains("only supports Latin-1")
        }))
    })?;
    Ok(warning)
}
pub(super) fn modal(f: &mut Harness, viewer: &Value) -> Result<Value> {
    let dialog = wait("owned modal clipboard warning window", || {
        Ok(nodes(&f.tree()?)
            .into_iter()
            .find(|node| node["name"] == "Clipboard transfer"))
    })?;
    save(&f.out.join("legacy-warning-tree.json"), &f.tree()?)?;
    ensure(
        dialog["pid"] == viewer["pid"]
            && dialog["lumen_relationships"]["parent"] == viewer["id"]
            && (dialog["lumen_relationships"]["modal"].is_null()
                || dialog["lumen_relationships"]["modal"] == true),
        "Clipboard warning is not modal to the originating connection",
    )?;
    let modal_semantics = f.semantics()?;
    ensure(
        modal_semantics
            .iter()
            .any(|row| row["states"]["modal"] == true && row["pid"] == viewer["pid"]),
        "Actual GTK warning does not advertise modal accessibility state",
    )?;
    ensure(
        nodes(&f.tree()?)
            .iter()
            .filter(|node| node["name"] == "Clipboard transfer")
            .count()
            == 1,
        "Clipboard rejection created duplicate warning windows",
    )?;
    save(&f.out.join("legacy-warning-tree.json"), &f.tree()?)?;
    Ok(dialog)
}
pub(super) fn close(f: &mut Harness, dialog: &Value) -> Result<()> {
    let close = wait("legacy warning close button", || {
        Ok(f.semantics()?
            .into_iter()
            .find(|row| row["role"] == "button" && row["name"] == "Close"))
    })?;
    let dialog_id = dialog["id"].as_u64().ok_or("Captured warning identity")?;
    f.ipc(&[&format!("[con_id={dialog_id}] focus")])?;
    let reference = &close["reference"];
    ensure(
        f.observer.as_ref().ok_or("Observer")?.focus(
            &(
                reference[0].as_str().ok_or("Close owner")?.to_owned(),
                reference[1].as_str().ok_or("Close path")?.to_owned(),
            ),
            Duration::from_millis(500),
        )?,
        "Captured warning Close control refused focus",
    )?;
    f.keyboard
        .as_mut()
        .ok_or("Keyboard")?
        .key(&["-k", "Return"])?;
    Ok(())
}
