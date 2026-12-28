use super::*;
pub(super) fn preview(f: &mut Fixture) -> Result<Value> {
    let saved_before_crash = item(&f.state()?)?.clone();
    let value = f.state()?;
    let clock = card(&value)?;
    let start = (
        number(&clock["x"])? + number(&clock["width"])? - 25.0,
        number(&clock["y"])? + 14.0,
    );
    f.cursor(start.0.round() as i64, start.1.round() as i64)?;
    f.pointer("p\n")?;
    f.cursor(
        (start.0 + 80.0).round() as i64,
        (start.1 + 40.0).round() as i64,
    )?;
    wait_true("move before shell crash", || {
        Ok(card(&f.state()?)?["moving"] == true)
    })?;
    Ok(saved_before_crash)
}
pub(super) fn editable(f: &mut Fixture, document: &Path, identity: &Identity) -> Result<()> {
    let tree = f.tree()?;
    let current = node(&tree, "app_id", "lumen-recovery-document")
        .ok_or("Document lost during shell crash")?;
    require(
        current["id"] == identity.0 && current["pid"] == identity.1,
        "Document native identity changed",
    )?;
    f.call("swaymsg", &[&format!("[con_id={}]", identity.0), "focus"])?;
    f.key(&["recovery-document-still-editable", "-k", "Return"])?;
    wait_true("document editable after crash", || {
        Ok(document.exists()
            && fs::read_to_string(document)?.contains("recovery-document-still-editable"))
    })?;
    Ok(())
}
pub(super) fn recovered(f: &mut Fixture) -> Result<()> {
    f.call("swaymsg", &["workspace", "1"])?;
    f.click(20, 850)?;
    wait_true("recovered mask", || Ok(f.state()?["background"] == 1))?;
    let value = f.state()?;
    let clock = card(&value)?;
    f.click(
        number(&clock["x"])?.round() as i64 + 90,
        number(&clock["y"])?.round() as i64 + 70,
    )?;
    wait_true(
        "recovered activation",
        || Ok(f.state()?["activations"] == 1),
    )?;
    pause(200);
    require(
        f.state()?["activations"] == 1,
        "Recovery duplicated activation",
    )?;
    f.ipc("capture", &[])?;
    Ok(())
}
