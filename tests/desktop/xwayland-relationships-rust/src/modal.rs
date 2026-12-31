use super::*;

pub(super) fn siblings(f: &mut Fixture, parent_xid: i64) -> Result<()> {
    f.command(0, "parent", 2, parent_xid)?;
    f.command(0, "modal", 1, 1)?;
    f.command(0, "modal", 2, 1)?;
    wait("two actual modal siblings", || {
        Ok(
            (f.relation(0, 1)?["modal"] == true && f.relation(0, 2)?["modal"] == true)
                .then_some(()),
        )
    })?;
    Ok(())
}

pub(super) fn ambiguous(f: &mut Fixture) -> Result<()> {
    f.focus(1, 0, None)?;
    let parent_id = i(&f.mapped(0, 0)?, "id")?;
    f.ipc(&format!("[con_id={parent_id}] focus"))?;
    require(
        f.focused(1, 0)?,
        "Ambiguous modal siblings stole unrelated focus",
    )?;
    f.type_only(1, 0, &[(0, 0), (0, 1), (0, 2)])?;
    f.command(0, "modal", 1, 0)?;
    f.command(0, "modal", 2, 0)?;
    f.checks.push(
        "Ambiguous live modal siblings reject parent activation and never select arbitrary sibling",
    );

    Ok(())
}

pub(super) fn unrelated(f: &mut Fixture) -> Result<()> {
    f.command(0, "parent", 2, 0)?;
    f.command(0, "modal", 2, 1)?;
    f.relation_wait(
        "parentless modal",
        |r| r["modal"] == true && r["parent"].is_null(),
        0,
        2,
    )?;
    require(
        f.mapped(0, 2)?["lumen_pair"]["eligible"] == false,
        "Parentless modal became pair eligible",
    )?;
    Ok(())
}

pub(super) fn reject_focus(f: &mut Fixture) -> Result<()> {
    let first_id = i(&f.mapped(0, 0)?, "id")?;
    let modal_id = i(&f.mapped(0, 2)?, "id")?;
    let (status, text) = f.call(&["-r", &format!("lumen_pair create {first_id} {modal_id}")])?;
    let result: Value = serde_json::from_str(&text)?;
    require(
        status.code() == Some(2)
            && result[0]["success"] == false
            && f.mapped(0, 0)?["lumen_pair"]["id"].is_null(),
        "Parentless modal pairing was not rejected",
    )?;
    f.command(0, "modal", 2, 0)?;
    f.checks.push("Actual parentless modal is ineligible for paired primary membership and create fails without \
        changing partner");

    Ok(())
}

pub(super) fn cross_client(f: &mut Fixture) -> Result<()> {
    let second_xid = f.xid(1, 0)?;
    f.command(0, "parent", 1, second_xid)?;
    f.command(0, "pid", 1, f.clients[1].child.id() as i64)?;
    f.relation_wait(
        "crossprocess hint unknown",
        |r| r["parent_supported"] == false,
        0,
        1,
    )?;
    let node = f.mapped(0, 1)?;
    let relation = f.relation(0, 1)?;
    require(
        i(&node, "pid")? == f.clients[0].child.id() as i64
            && relation["parent"].is_null()
            && relation["modal"].is_null(),
        "Cross-process or forged PID changed ownership",
    )?;
    f.command(0, "property", 1, 1)?;
    f.focus(1, 0, None)?;
    f.type_only(1, 0, &[(0, 0), (0, 1), (0, 2)])?;
    f.command(0, "property", 1, 0)?;
    f.checks.push("Cross-process parent and forged _NET_WM_PID cannot change XRes PID, confer ancestry or steal \
        unrelated keyboard input");

    Ok(())
}

pub(super) fn unmap(f: &mut Fixture, parent_xid: i64) -> Result<i64> {
    f.command(0, "parent", 1, parent_xid)?;
    f.command(0, "unmap", 0, 0)?;
    f.node_wait("parent actual unmap", |n| n.is_none(), 0, 0)?;
    require(
        f.relation(0, 1)?["parent"].is_null(),
        "Unmapped parent left stale link",
    )?;
    f.map(0, 0)?;
    let parent_id = i(&f.mapped(0, 0)?, "id")?;
    f.relation_wait("parent actual remap", |r| r["parent"] == parent_id, 0, 1)?;
    Ok(parent_id)
}

pub(super) fn destroy(f: &mut Fixture, parent_id: i64) -> Result<()> {
    f.command(0, "destroy", 0, 0)?;
    f.node_wait("parent actual destroy", |n| n.is_none(), 0, 0)?;
    f.relation_wait("destroy clears child link", |r| r["parent"].is_null(), 0, 1)?;
    f.command(0, "new", 0, 0)?;
    f.map(0, 0)?;
    require(
        i(&f.mapped(0, 0)?, "id")? != parent_id && f.relation(0, 1)?["parent"].is_null(),
        "New parent inherited stale conId",
    )?;
    f.checks.push(
        "Parent unmap/remap/destroy and replacement retire stale conIds without retargeting child",
    );

    Ok(())
}
