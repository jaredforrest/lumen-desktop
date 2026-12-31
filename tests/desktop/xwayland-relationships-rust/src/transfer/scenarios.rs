use super::*;

pub(super) fn unknown(f: &mut Fixture, root: &Value) -> Result<()> {
    require(
        root["pid"] == 0,
        "XRes-disabled root did not retain unknown PID",
    )?;
    let tree = stable(f)?;
    policy::snapshot(&tree)?;
    require(
        policy::source(&tree, &root["id"]).is_err(),
        "Unknown XRes source offered transfer",
    )?;
    save("unknown-xres", &tree)?;
    f.checks
        .push("Actual XRes-disabled X11 root has no typed transfer source");
    Ok(())
}

pub(super) fn root_moves(f: &mut Fixture, root: &Value) -> Result<String> {
    require(
        root["shell"] == "xwayland" && i(root, "pid")? == i(&f.clients[0].state()?, "pid")?,
        "Actual XRes owner identity missing",
    )?;
    let original = f.location(0, 0)?.ok_or("Original workspace missing")?;
    move_family(f, "transfer-floating", false, "floating")?;
    move_family(f, &original, false, "floating-return")?;
    f.checks.push("Actual floating X11 transfer and return preserve native PID/foreign/XID and visible workspace");
    inactive_split_origin(f, &original)?;
    f.checks.push("Actual last tiled leaf leaves an inactive nonview split and retires its origin safely while \
        unrelated visible focus/input stay unchanged");
    Ok(original)
}

pub(super) fn map_child(f: &mut Fixture, root: &Value, original: &str) -> Result<i64> {
    let xid = f.xid(0, 0)?;
    f.command(0, "parent", 1, xid)?;
    f.command(0, "property", 1, 0)?;
    f.map(0, 1)?;
    f.relation_wait(
        "known same-process nonmodal child",
        |r| r["parent"] == root["id"] && r["parent_supported"] == true && r["modal"] == false,
        0,
        1,
    )?;
    ipc!(
        f,
        "[con_id={}] floating enable, resize set 300 180, move position 200 180",
        i(&f.mapped(0, 1)?, "id")?
    )?;
    ipc!(
        f,
        "[con_id={}] move container to workspace {}",
        i(&f.mapped(0, 1)?, "id")?,
        original
    )?;
    Ok(xid)
}

pub(super) fn family(f: &mut Fixture, root: &Value, original: &str) -> Result<()> {
    move_family(f, "transfer-family", true, "floating-family")?;
    move_family(f, original, true, "floating-family-return")?;
    f.checks.push(
        "Actual same-PID nonmodal X11 family moves atomically with exact identity and child offset/size preservation");
    ipc!(f, "[con_id={}] floating disable", i(root, "id")?)?;
    f.node_wait(
        "tiled root",
        |n| n.is_some_and(|n| matches!(n["floating"].as_str(), Some("auto_off" | "user_off"))),
        0,
        0,
    )?;
    move_family(f, "transfer-tiled", true, "tiled-family")?;
    move_family(f, original, true, "tiled-family-return")?;
    f.checks.push("Actual tiled X11 root carries ordinary floating descendants and preserves their relative placement");
    Ok(())
}

pub(super) fn stale(f: &mut Fixture, root: &Value) -> Result<()> {
    ipc!(f, "[con_id={}] floating enable", i(root, "id")?)?;
    let current_root = f.mapped(0, 0)?;
    let stale = capture(f, &current_root, "transfer-stale", false)?;
    ipc!(f, "[con_id={}] resize set 540 330", i(root, "id")?)?;
    refuse(f, &stale, "stale-root-frame", false, None)?;
    let current_root = f.mapped(0, 0)?;
    let stale = capture(f, &current_root, "transfer-stale", false)?;
    ipc!(
        f,
        "[con_id={}] resize set 340 210",
        i(&f.mapped(0, 1)?, "id")?
    )?;
    refuse(f, &stale, "stale-child-frame", false, None)?;
    f.checks.push(
        "Captured X11 root and descendant geometry races refuse with full native tree unchanged",
    );
    Ok(())
}

pub(super) fn foreign(f: &mut Fixture, xid: i64) -> Result<()> {
    f.command(0, "unmap", 1, 0)?;
    f.node_wait("old child retired", |node| node.is_none(), 0, 1)?;
    f.command(1, "parent", 1, xid)?;
    f.command(1, "property", 1, 0)?;
    f.map(1, 1)?;
    f.relation_wait(
        "cross-process ancestry unsupported",
        |r| r["parent_supported"] == false && r["parent"].is_null(),
        1,
        1,
    )?;
    Ok(())
}

pub(super) fn reject_foreign(f: &mut Fixture, root: &Value) -> Result<()> {
    let tree = stable(f)?;
    let child = f.mapped(1, 1)?;
    require(
        child["window_properties"]["transient_for"] == root["window"]
            && child["pid"] != root["pid"],
        "Cross-PID raw native edge not established",
    )?;
    require(
        policy::source(&tree, &root["id"]).is_err(),
        "Unsupported raw child silently omitted by typed family",
    )?;
    let current_root = f.mapped(0, 0)?;
    let forged = capture(f, &current_root, "transfer-cross-pid", true)?;
    refuse(
        f,
        &forged,
        "cross-pid-child",
        true,
        Some("unsupported or excessive window family"),
    )?;
    f.checks.push(
        "Actual unsupported cross-PID transient edge refuses status and forged fresh native transfer without mutation");
    Ok(())
}

pub(super) fn replace(f: &mut Fixture) -> Result<()> {
    f.command(1, "unmap", 1, 0)?;
    f.node_wait("cross-process child retired", |node| node.is_none(), 1, 1)?;
    let current_root = f.mapped(0, 0)?;
    let stale = capture(f, &current_root, "transfer-replaced", false)?;
    let old = f.mapped(0, 0)?;
    f.command(0, "destroy", 0, 0)?;
    f.node_wait("captured root retired", |node| node.is_none(), 0, 0)?;
    f.command(0, "new", 0, 0)?;
    let replacement = f.map(0, 0)?;
    require(
        identity(&old) != identity(&replacement),
        "Replacement did not change native identity",
    )?;
    refuse(f, &stale, "retired-replaced-root", false, None)?;
    f.checks.push("Closed/replaced X11 capture cannot transfer its replacement through stale immutable authority");
    Ok(())
}

pub(super) fn project(f: &mut Fixture, index: usize, label: &str, root: &Value) -> Result<()> {
    let node = f.mapped(0, index)?;
    f.ipc(&projection_command(&node, true)?)?;
    wait("actual unowned native projection enabled", || {
        Ok((f.mapped(0, index)?["lumen_all_desktops"]["enabled"] == true).then_some(()))
    })?;
    let tree = stable(f)?;
    require(
        policy::source(&tree, &root["id"]).is_err(),
        "Enabled native projection offered transfer",
    )?;
    let current_root = f.mapped(0, 0)?;
    let forged = capture(f, &current_root, "transfer-projected", true)?;
    refuse(
        f,
        &forged,
        label,
        true,
        Some("retained all-desktop presentation"),
    )?;
    Ok(())
}

pub(super) fn clear(f: &mut Fixture, index: usize, root: &Value) -> Result<()> {
    let node = f.mapped(0, index)?;
    f.ipc(&projection_command(&node, false)?)?;
    wait("explicit projection cleared", || {
        Ok((f.mapped(0, index)?["lumen_all_desktops"]["enabled"] == false).then_some(()))
    })?;
    require(
        policy::source(&stable(f)?, &root["id"]).is_ok(),
        "Explicitly cleared native projection still prevented transfer",
    )?;
    Ok(())
}
