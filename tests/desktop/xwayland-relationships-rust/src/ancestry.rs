use super::*;

pub(super) fn owners(f: &mut Fixture) -> Result<()> {
    require(
        f.clients[0].state()?["xres"] == true && f.clients[1].state()?["xres"] == true,
        "XRes ownership unavailable",
    )?;
    require(
        i(&f.node(0, 0)?.ok_or("First surface missing")?, "pid")? == f.clients[0].child.id() as i64,
        "First XRes PID differs",
    )?;
    require(
        i(&f.node(1, 0)?.ok_or("Second surface missing")?, "pid")?
            == f.clients[1].child.id() as i64,
        "Second XRes PID differs",
    )?;
    Ok(())
}

pub(super) fn parent(f: &mut Fixture) -> Result<i64> {
    let parent_xid = f.xid(0, 0)?;
    f.command(0, "parent", 1, parent_xid)?;
    f.map(0, 1)?;
    let parent_id = i(&f.mapped(0, 0)?, "id")?;
    f.relation_wait(
        "live same-XRes-process ancestry",
        |r| r["parent"] == parent_id,
        0,
        1,
    )?;
    let relation = f.relation(0, 1)?;
    require(
        relation["parent_supported"] == true && relation["modal"] == false,
        "Initial ancestry metadata differs",
    )?;
    f.checks
        .push("Actual XRes process identities and live WM_TRANSIENT_FOR map to exact parent conId");

    Ok(parent_xid)
}

pub(super) fn utility(f: &mut Fixture) -> Result<()> {
    f.focus(0, 1, None)?;
    f.type_only(0, 1, &[(0, 0), (1, 0)])?;
    f.focus(0, 0, None)?;
    f.type_only(0, 0, &[(0, 1), (1, 0)])?;
    f.focus(1, 0, None)?;
    f.type_only(1, 0, &[(0, 0), (0, 1)])?;
    f.checks.push("Utility/document/other-process focus sequence delivers each physical key only to the captured \
        native recipient");
    Ok(())
}

pub(super) fn initial_modal(f: &mut Fixture, parent_xid: i64) -> Result<()> {
    f.command(0, "parent", 2, parent_xid)?;
    f.command(0, "property", 2, 1)?;
    f.map(0, 2)?;
    f.focus(0, 0, Some((0, 2)))?;
    f.type_only(0, 2, &[(0, 0), (0, 1), (1, 0)])?;
    f.checks.push("Initially modal child receives parent-targeted focus and typing without redirecting unrelated app");

    Ok(())
}

pub(super) fn add_modal(f: &mut Fixture) -> Result<()> {
    f.command(0, "modal", 2, 0)?;
    f.relation_wait(
        "client-message modal removal",
        |r| r["modal"] == false,
        0,
        2,
    )?;
    f.focus(0, 0, None)?;
    f.command(0, "modal", 2, 1)?;
    wait("live modal add immediate focus reconciliation", || {
        Ok((f.focused(0, 2)? && f.relation(0, 2)?["modal"] == true).then_some(()))
    })?;
    f.type_only(0, 2, &[(0, 0), (1, 0)])?;
    Ok(())
}

pub(super) fn remove_modal(f: &mut Fixture) -> Result<()> {
    f.command(0, "modal", 2, 0)?;
    f.relation_wait("live modal remove", |r| r["modal"] == false, 0, 2)?;
    f.focus(0, 0, None)?;
    f.command(0, "property", 2, 1)?;
    f.node_wait(
        "property modal add",
        |n| n.is_some_and(|n| n["focused"] == true),
        0,
        2,
    )?;
    f.command(0, "property", 2, 0)?;
    f.relation_wait(
        "property deletion resets modal",
        |r| r["modal"] == false,
        0,
        2,
    )?;
    f.focus(0, 0, None)?;
    f.checks.push("Actual EWMH client-message and property add/remove/delete reconcile modality live with no sticky \
        retired state");

    Ok(())
}

pub(super) fn reparent(f: &mut Fixture) -> Result<i64> {
    let utility_xid = f.xid(0, 1)?;
    f.command(0, "parent", 2, utility_xid)?;
    let utility_id = i(&f.mapped(0, 1)?, "id")?;
    f.relation_wait("actual reparent", |r| r["parent"] == utility_id, 0, 2)?;
    f.command(0, "parent", 2, 0)?;
    f.relation_wait(
        "actual detach",
        |r| r["parent"].is_null() && r["parent_supported"] == true,
        0,
        2,
    )?;
    f.checks
        .push("Live reparent/detach updates exact parent metadata");

    Ok(utility_xid)
}

pub(super) fn cycle(f: &mut Fixture, parent_xid: i64, utility_xid: i64) -> Result<()> {
    f.command(0, "parent", 1, parent_xid)?;
    f.command(0, "parent", 0, utility_xid)?;
    wait("upstream rejects cyclic parent hint", || {
        Ok((f.relation(0, 0)?["parent"].is_null()
            && f.relation(0, 1)?["parent"] == i(&f.mapped(0, 0)?, "id")?)
        .then_some(()))
    })?;
    f.focus(0, 0, None)?;
    f.type_only(0, 0, &[(0, 1), (0, 2), (1, 0)])?;
    f.command(0, "parent", 0, 0)?;
    f.checks.push("Actual cycle attempt is rejected by pinned XWM and preserves acyclic ancestry without hangs or \
        arbitrary focus redirection");

    Ok(())
}
