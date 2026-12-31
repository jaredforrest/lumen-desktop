use super::*;
pub(super) fn press(t: &mut Test) -> Result<(String, Value)> {
    t.unmarker("hold-search-picture")?;
    t.query("ext:txt")?;
    t.settled("ext:txt")?;
    let captured = t.selected()?["path"]
        .as_str()
        .ok_or("captured path")?
        .to_owned();
    t.pointer_down("Open")?;
    let pressed = wait("physical preview button press and focus", 12, || {
        let button: Value = serde_json::from_str(&t.ipc("button", &["Open"])?)?;
        Ok((button["pressed"] == true && button["activeFocus"] == true).then_some(button))
    })?;
    t.key(&["-k", "Down"])?;
    ensure(
        t.selected()?["path"] == captured && t.opened()?.len() == 3,
        "Preview-focused Down changed the selected resource or dispatched during held press",
    )?;
    Ok((captured, pressed))
}
pub(super) fn remove(t: &mut Test, captured: &str) -> Result<Value> {
    fs::remove_file(&captured)?;
    let removed = wait("held preview selected resource removal", 12, || {
        let state = t.state()?;
        Ok((state["selected"] == -1
            && state["results"]
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["path"] != captured)))
        .then_some(state))
    })?;
    t.pointer_up()?;
    Ok(removed)
}
pub(super) fn reopen(
    t: &mut Test,
    captured: String,
    pressed: Value,
    removed: Value,
) -> Result<String> {
    t.reopen()?;
    t.query("neighbor")?;
    t.settled("neighbor")?;
    ensure(
        t.opened()?.len() == 3,
        "Held preview release opened a removed or replacement resource",
    )?;
    let fresh = t.selected()?["path"]
        .as_str()
        .ok_or("fresh selected path")?
        .to_owned();
    fs::write(
        t.f.out.join("held-preview-refusal.json"),
        serde_json::to_vec_pretty(
            &json!({"capturedPath":captured,"physicalButton":pressed,"afterRemoval":removed,"freshPath":fresh,
                    "openedAfterRelease":t.opened()?}),
        )?,
    )?;
    Ok(fresh)
}
pub(super) fn open(t: &mut Test, fresh: String) -> Result<()> {
    t.pointer("Open")?;
    wait("captured preview button", 12, || {
        Ok((t.opened()?.len() == 4).then_some(()))
    })?;
    ensure(
        t.opened()?.last() == Some(&json!([uri(Path::new(&fresh))])),
        "Fresh preview press opened wrong resource",
    )?;
    t.check(
        "physical preview focus keeps Down in preview; held Open refuses removed selection and fresh press opens exact \
            current resource",
    );
    Ok(())
}
