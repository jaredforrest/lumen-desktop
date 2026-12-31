use super::*;
fn scale(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    exported_open(f)?;
    let exported_text: Value = serde_json::from_str(&globalmenu(f, "layout", &[])?)?;
    let samples = exported_text
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|card| card["rows"].as_array().into_iter().flatten())
        .flat_map(|row| row["text"].as_array().into_iter().flatten())
        .collect::<Vec<_>>();
    require(
        samples.iter().any(|row| {
            row["text"] == "Checked Command" && row["size"] == 20 && row["truncated"] == false
        }) && samples
            .iter()
            .any(|row| row["text"] == "⌃K" && row["size"] == 18 && row["truncated"] == false),
        "Enlarged production exported label or accelerator missing",
    )?;
    save(&f.options.output.join("exported-text.json"), &exported_text)?;
    checks
        .push("Production exported label and accelerator scale to 150 percent without truncation");
    Ok(())
}
fn check_state(f: &mut Fixture) -> Result<()> {
    f.key(&["-k", "Down"])?;
    wait_true("skip disabled and separator", || selected(f, 13))?;
    let checked = wait("semantic checked item", || f.named("Checked Command"))?;
    require(
        checked.role == "menu item" && checked.enabled && checked_state(f, &checked.reference)?,
        "Checked item semantics missing",
    )?;
    require(
        description(f, &checked.reference)?.contains('K'),
        "Shortcut accessibility description missing",
    )?;
    let unavailable = wait("semantic unavailable row", || f.named("Unavailable"))?;
    require(!unavailable.enabled, "Unavailable row enabled")?;
    Ok(())
}
fn traverse(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.key(&["-k", "Right"])?;
    wait_true("Right skips disabled heading", || path(f, &[20]))?;
    f.key(&["-k", "Left"])?;
    wait_true("Left returns enabled heading", || path(f, &[10]))?;
    f.key(&["-k", "Left"])?;
    wait_true("exported to owned application heading", || {
        let state = state(f)?;
        Ok(state["menu"] == "Application" && state["exportPath"] == json!([]))
    })?;
    require(
        state(f)?["target"] == EXPORTER_WINDOW,
        "Owned heading lost exporter target",
    )?;
    f.key(&["-k", "Right"])?;
    wait_true("owned heading returns to captured exporter", || {
        path(f, &[10])
    })?;
    require(
        events(f)?.is_empty(),
        "Heading traversal dispatched an event",
    )?;
    checks.push(
        "Physical heading ring spans owned and exported headings, skips disabled items and retains invoking window");

    Ok(())
}
fn revise(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.key(&["-k", "Left"])?;
    wait_true("captured owned heading before exporter change", || {
        Ok(state(f)?["menu"] == "Application")
    })?;
    let revision = state(f)?["bridge"]["revision"]
        .as_u64()
        .ok_or("Missing revision")?;
    exporter_call(f, "Change", Some("revision"))?;
    wait_true("latest exporter generation while display held", || {
        Ok(state(f)?["latestBridge"]["revision"] == revision + 1)
    })?;
    f.key(&["-k", "Right"])?;
    wait_true("changed heading context cancels", || {
        let state = state(f)?;
        Ok(state["menu"] == "" && state["exportPath"] == json!([]))
    })?;
    require(events(f)?.is_empty(), "Changed heading dispatched")?;
    checks.push("Exporter revision change while an owned heading holds display cancels captured heading traversal");

    Ok(())
}
fn submenu(f: &mut Fixture) -> Result<()> {
    exported_open(f)?;
    f.key(&["-k", "Down"])?;
    for _ in 0..6 {
        if selected(f, 14)? {
            break;
        }
        f.key(&["-k", "Down"])?;
    }
    require(selected(f, 14)?, "Nested parent not selected")?;
    f.key(&["-k", "Right"])?;
    wait_true("Right enters child", || {
        Ok(path(f, &[10, 14])? && selected(f, 141)?)
    })?;
    Ok(())
}
fn back(f: &mut Fixture) -> Result<()> {
    f.key(&["-k", "Left"])?;
    wait_true("Left restores parent selection", || {
        Ok(path(f, &[10])? && selected(f, 14)?)
    })?;
    f.key(&["-k", "Right"])?;
    wait_true("re-enter child", || path(f, &[10, 14]))?;
    f.key(&["-k", "Escape"])?;
    wait_true("Escape closes one child level", || path(f, &[10]))?;
    f.key(&["-k", "Escape"])?;
    wait_true("Escape dismisses root", || path(f, &[]))?;
    Ok(())
}
fn dismiss(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    let before = exporter_status(f)?["keys"]
        .as_array()
        .ok_or("No key list")?
        .len();
    f.key(&["-k", "k"])?;
    wait_true("exact original client input after nested Escape", || {
        Ok(exporter_status(f)?["keys"]
            .as_array()
            .is_some_and(|keys| keys.len() == before + 1))
    })?;
    require(events(f)?.is_empty(), "Nested navigation dispatched")?;
    checks.push("Nested Right/Left and one-level Escape retain parent selection and restore original native input");

    Ok(())
}
pub(super) fn run(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    scale(f, checks)?;
    check_state(f)?;
    traverse(f, checks)?;
    revise(f, checks)?;
    submenu(f)?;
    back(f)?;
    dismiss(f, checks)?;
    Ok(())
}
