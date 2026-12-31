use super::*;

pub(super) fn close_target(f: &mut Fixture, second: &Value, other_id: &Value) -> Result<()> {
    focus(f, other_id)?;
    let decision = select(f)?;
    let commits = decision["commits"].clone();
    retire(f, "close second")?;
    closed(f, second)?;
    physical(f, "Return")?;
    wait_true("closed captured window rejects physical commit", || {
        let status = state(f)?;
        Ok(status["switcher"]["visible"] == false
            && status["switcher"]["commits"] == commits
            && status["switcher"]["phase"] == "cancelled")
    })?;
    require(
        focused(f)?["id"] == *other_id,
        "Closed captured target fell back to its sibling",
    )?;
    Ok(())
}

pub(super) fn create_replacement(
    f: &mut Fixture,
    other_id: &Value,
    owner: usize,
    first: &Value,
    second: &Value,
) -> Result<Value> {
    // Create a fresh same-process duplicate, focus it to make a genuine new MRU
    // capture, then replace it after preview. Neither sibling nor replacement
    // is authorized by that old captured decision.
    retire(f, "replace second")?;
    let replacement = wait("new same-process native surface", || {
        Ok(nodes(f, APP)?
            .into_iter()
            .find(|r| r["id"] != *first && r["id"] != *second)
            .map(|r| r["id"].clone()))
    })?;
    focus(f, &replacement)?;
    backing(f, &replacement)?;
    focus(f, other_id)?;
    capture(f, &replacement, f.processes[owner].0.id())?;
    Ok(replacement)
}

pub(super) fn replace_during_preview(
    f: &mut Fixture,
    second: &Value,
    replacement: &Value,
    first: &Value,
) -> Result<(Value, Value)> {
    let decision = select(f)?;
    let commits = decision["commits"].clone();
    retire(f, "close second")?;
    closed(f, replacement)?;
    retire(f, "replace second")?;
    let newer = wait("replacement surface cannot inherit capture", || {
        Ok(nodes(f, APP)?
            .into_iter()
            .find(|r| r["id"] != *first && r["id"] != *second && r["id"] != *replacement)
            .map(|r| r["id"].clone()))
    })?;
    Ok((commits, newer))
}

pub(super) fn restore_focus(f: &mut Fixture, other_id: &Value, other: usize) -> Result<()> {
    // The overlay still owns exclusive keyboard focus. Ask the compositor to
    // restore the exact underlying owner without treating its focused flag as
    // visible native focus until the physical decision releases that overlay.
    let before_restore = f.tree()?;
    require(
        nodes(f, OTHER)?
            .iter()
            .any(|row| row["id"] == *other_id && row["pid"] == f.processes[other].0.id()),
        "Underlying source container no longer belongs to the captured client",
    )?;
    let restore_reply: Value = serde_json::from_str(&f.call(
        "swaymsg",
        &[
            "-r",
            &format!(
                "[con_id={}]",
                other_id.as_u64().ok_or("Underlying source conID")?
            ),
            "focus",
        ],
    )?)?;
    require(
        restore_reply
            .as_array()
            .is_some_and(|rows| !rows.is_empty() && rows.iter().all(|row| row["success"] == true)),
        "Compositor rejected exact underlying source focus",
    )?;
    save(
        &f.options
            .output
            .join("window-mru-exclusive-source-restore.json"),
        &json!({"sourceConId":other_id,"sourcePid":f.processes[other].0.id(),"before":before_restore,
                "reply":restore_reply,"after":f.tree()?,"switcher":state(f)?["switcher"]}),
    )?;
    Ok(())
}

pub(super) fn reject_replacement(
    f: &mut Fixture,
    owner: usize,
    commits: &Value,
    other_id: &Value,
) -> Result<()> {
    physical(f, "Return")?;
    wait_true(
        "same-process replacement rejects stale physical commit",
        || {
            let status = state(f)?;
            Ok(status["switcher"]["visible"] == false
                && status["switcher"]["commits"] == *commits
                && status["switcher"]["phase"] == "cancelled"
                && focused(f)?["id"] == *other_id)
        },
    )?;
    require(
        focused(f)?["id"] == *other_id && f.processes[owner].alive()?,
        "Replacement inherited retired capture",
    )?;
    Ok(())
}

pub(super) fn check_shutdown(f: &mut Fixture) -> Result<()> {
    for child in f.processes.iter_mut().rev() {
        child.stop()?;
    }
    for name in ["desktop.log", "desktop-restarted.log"] {
        let log = fs::read_to_string(f.options.output.join(name))?;
        for marker in [
            "TypeError:",
            "ReferenceError:",
            "Failed to load configuration",
        ] {
            require(
                !log.contains(marker),
                format!("Native window MRU shell error {marker}"),
            )?;
        }
    }
    Ok(())
}
