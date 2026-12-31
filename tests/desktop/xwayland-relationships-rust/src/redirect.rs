use super::*;

pub(super) fn reset_window(f: &mut Fixture, owner_xid: i64) -> Result<()> {
    f.command(0, "override", 3, 1)?;
    f.node_wait("rapid remap unmanaged role", |node| node.is_none(), 0, 3)?;
    f.command(0, "unmap", 3, 0)?;
    f.command(0, "override", 3, 0)?;
    f.command(0, "parent", 3, owner_xid)?;
    f.command(0, "property", 3, 1)?;
    Ok(())
}

pub(super) fn map(f: &mut Fixture) -> Result<()> {
    f.command(0, "override", 3, 1)?;
    f.command(0, "map", 3, 0)?;
    wait("actual mapped override-redirect surface", || {
        let state = f.clients[0].state()?;
        Ok((state["windows"][3]["mapState"] == 2
            && state["windows"][3]["overrideRedirect"] == 1
            && f.node(0, 3)?.is_none())
        .then_some(()))
    })?;
    let override_xid = f.xid(0, 3)?;
    f.command(0, "parent", 1, override_xid)?;
    f.relation_wait(
        "managed child rejects unmanaged parent",
        |r| r["parent_supported"] == false && r["parent"].is_null(),
        0,
        1,
    )?;
    f.focus(0, 1, None)?;
    f.type_only(0, 1, &[(0, 0), (1, 0)])?;
    Ok(())
}

pub(super) fn manage(f: &mut Fixture) -> Result<()> {
    f.command(0, "override", 3, 0)?;
    let managed = i(&f.mapped(0, 3)?, "id")?;
    f.relation_wait(
        "unmanaged parent becomes managed",
        |r| r["parent"] == managed,
        0,
        1,
    )?;
    f.command(0, "override", 3, 1)?;
    wait("managed parent becomes unmanaged", || {
        Ok(
            (f.node(0, 3)?.is_none() && f.relation(0, 1)?["parent_supported"] == false)
                .then_some(()),
        )
    })?;
    f.focus(0, 1, None)?;
    f.type_only(0, 1, &[(0, 0), (1, 0)])?;
    f.command(0, "parent", 1, 0)?;
    f.command(0, "unmap", 3, 0)?;
    f.command(0, "override", 3, 0)?;
    f.checks.push("Actual managed child rejects same-PID override-redirect parent safely through managed/unmanaged \
        transitions without wrong casts or key targets");

    Ok(())
}

pub(super) fn create_pair(f: &mut Fixture) -> Result<(i64, i64)> {
    let owner = i(&f.mapped(0, 0)?, "id")?;
    let partner = i(&f.mapped(1, 0)?, "id")?;
    f.ipc(&format!("lumen_pair create {owner} {partner}"))?;
    f.node_wait(
        "actual X11 primary pair",
        |n| n.is_some_and(|n| n["lumen_pair"]["partner"] == partner),
        0,
        0,
    )?;
    Ok((owner, partner))
}

pub(super) fn map_modal(f: &mut Fixture, owner: i64) -> Result<i64> {
    let owner_xid = f.xid(0, 0)?;
    f.command(0, "parent", 3, owner_xid)?;
    f.command(0, "property", 3, 1)?;
    f.map(0, 3)?;
    wait("actual mapped modal follows paired owner", || {
        Ok(
            (f.relation(0, 3)?["parent"] == owner && f.location(0, 3)? == f.location(0, 0)?)
                .then_some(()),
        )
    })?;
    f.focus(0, 0, Some((0, 3)))?;
    f.type_only(0, 3, &[(0, 0), (1, 0)])?;
    require(
        f.mapped(0, 3)?["lumen_pair"]["eligible"] == false,
        "Modal became pair eligible",
    )?;
    Ok(owner_xid)
}

pub(super) fn restore(f: &mut Fixture, owner: i64, partner: i64) -> Result<()> {
    f.ipc(&format!("lumen_pair leave {owner}"))?;
    wait("paired owner exit restores modal association", || {
        Ok((f.mapped(0, 0)?["lumen_pair"]["id"].is_null()
            && f.location(0, 3)? == f.location(0, 0)?)
        .then_some(()))
    })?;
    f.ipc(&format!("lumen_pair leave {partner}"))?;
    f.command(0, "parent", 3, 0)?;
    f.command(0, "property", 3, 0)?;
    wait(
        "actual dialog detaches without stale pair ownership",
        || {
            Ok((f.relation(0, 3)?["parent"].is_null()
                && f.mapped(0, 3)?["lumen_pair"]["eligible"] == true)
                .then_some(()))
        },
    )?;
    f.checks.push("Actual X11 primary pair admits a new same-process modal, routes exact input and restores/detaches \
        its owner without stranding it");
    Ok(())
}

pub(super) fn repeat(f: &mut Fixture, owner: i64, partner: i64, owner_xid: i64) -> Result<()> {
    f.ipc(&format!("lumen_pair create {owner} {partner}"))?;
    for iteration in 0..16 {
        redirect::reset_window(f, owner_xid)?;

        let remapped = f.map(0, 3)?;
        require(
            i(&remapped, "window")? == f.xid(0, 3)?,
            "Rapid remap changed X11 identity",
        )?;
        f.relation_wait(
            "rapid remap exact paired parent",
            |r| r["parent"] == owner,
            0,
            3,
        )?;
        f.focus(0, 0, Some((0, 3)))?;
        f.type_only(0, 3, &[(0, 0), (1, 0)])?;
        fs::write(
            format!("/artifacts/rapid-remap-{iteration}.json"),
            serde_json::to_vec_pretty(
                &json!({"iteration":iteration,"client":f.clients[0].state()?,"tree":f.tree()?}),
            )?,
        )?;
    }
    f.ipc(&format!("lumen_pair leave {owner}"))?;
    f.ipc(&format!("lumen_pair leave {partner}"))?;
    f.checks.push("Sixteen acknowledged rapid override/unmap/remap cycles retain the exact managed modal and physical \
        key recipient without a teardown wait");
    Ok(())
}
