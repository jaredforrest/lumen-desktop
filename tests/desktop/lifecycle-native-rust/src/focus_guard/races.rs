use super::*;

pub(super) fn unguarded(f: &mut Fixture, other: &Value, a: &Value, b: &Value) -> Result<()> {
    // Retain the old sampled-command race as an actual baseline on this compositor.
    focus(f, &other["id"])?;
    let baseline_tree = f.tree()?;
    let old = native_focus_plan(&baseline_tree, a["id"].as_i64().unwrap(), &[], true)?
        .command
        .ok_or("Baseline command")?;
    focus(f, &b["id"])?;
    yes(f, &old)?;
    require(
        focused(&f.tree()?)?["id"] == a["id"],
        "Unconditional baseline did not reproduce stale-focus dispatch",
    )?;
    save(
        &f.options.output.join("unguarded-race-baseline.json"),
        &json!({"captured":baseline_tree,"interveningConId":b["id"],"command":old,"after":f.tree()?}),
    )?;
    Ok(())
}

pub(super) fn change_source(f: &mut Fixture, other: &Value, a: &Value, b: &Value) -> Result<()> {
    focus(f, &other["id"])?;
    let stale = captured(f, &a["id"], &[], true)?;
    focus(f, &b["id"])?;
    dispatch(f, &stale, false, "source-race")?;
    Ok(())
}

pub(super) fn modal_redirect(
    f: &mut Fixture,
    other: &Value,
    a: &Value,
    modal: &Value,
    client: usize,
) -> Result<()> {
    focus(f, &other["id"])?;
    let stale = captured(f, &a["id"], &[], true)?;
    client_command(f, client, "modal")?;
    wait_true("actual new protocol modal", || {
        Ok(node(f, "Relationship 2")?["lumen_relationships"]["modal"] == true)
    })?;
    dispatch(f, &stale, false, "new-modal-race")?;
    let positive = captured(f, &a["id"], &[], true)?;
    dispatch(f, &positive, true, "positive-modal")?;
    require(
        focused(&f.tree()?)?["id"] == modal["id"],
        "Shared modal redirection changed",
    )?;
    client_command(f, client, "unmodal")?;
    Ok(())
}

pub(super) fn replace_target(
    f: &mut Fixture,
    other: &Value,
    b: &Value,
    client: usize,
) -> Result<Value> {
    focus(f, &other["id"])?;
    let stale = captured(f, &b["id"], &[], true)?;
    client_command(f, client, "close-second")?;
    wait_true("captured target actually closed", || {
        Ok(!flat(&f.tree()?).iter().any(|n| n["id"] == b["id"]))
    })?;
    dispatch(f, &stale, false, "closed-target-race")?;
    client_command(f, client, "reopen-second")?;
    let replacement = node(f, "Relationship 1")?;
    require(
        replacement["pid"] == b["pid"]
            && replacement["foreign_toplevel_identifier"] != b["foreign_toplevel_identifier"],
        "Replacement lacks distinct same-process surface witness",
    )?;
    focus(f, &other["id"])?;
    dispatch(f, &stale, false, "same-process-replacement-race")?;
    Ok(replacement)
}
