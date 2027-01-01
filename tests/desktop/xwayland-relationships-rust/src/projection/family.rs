use super::*;

pub(super) fn map(f: &mut Fixture, first: &Value) -> Result<Value> {
    let parent = f.xid(0, 0)?;
    f.command(0, "parent", 1, parent)?;
    f.map(0, 1)?;
    f.relation_wait("actual X11 owner", |r| r["parent"] == first["id"], 0, 1)?;
    let utility = wait("published owned X11 projection observation", || {
        let node = state(f, 0, 1, Expected::Unsupported)?;
        Ok((metadata(&node)?["revision"] != "0").then_some(node))
    })?;
    require(
        metadata(&utility)?["reason"] == "owned-family-pending",
        "Owned child must await its own explicit projection intent",
    )?;
    Ok(utility)
}

pub(super) fn pending(f: &mut Fixture, utility: &Value) -> Result<Value> {
    let pending_owner = state(f, 0, 0, Expected::Pending)?;
    require(
        metadata(&pending_owner)?["reason"] == "owned-family-pending",
        "Incomplete native family did not suspend owner",
    )?;
    let utility_identity = identity(utility);
    save(
        "projection-owned-pending.json",
        &json!({"owner":pending_owner,"child":utility}),
    )?;
    Ok(utility_identity)
}

pub(super) fn enable(
    f: &mut Fixture,
    origin: &Value,
    utility: &Value,
    utility_identity: &Value,
) -> Result<()> {
    apply(f, utility, true)?;
    let enabled_utility = state(f, 0, 1, Expected::Enabled)?;
    let enabled_owner = state(f, 0, 0, Expected::Enabled)?;
    require(
        identity(&enabled_utility) == *utility_identity
            && metadata(&enabled_owner)?["origin_workspace"] == origin["origin_workspace"]
            && metadata(&enabled_utility)?["origin_workspace"] == origin["origin_workspace"],
        "Explicit family completion changed source identity, frame or structural origin",
    )?;
    save(
        "projection-owned-enabled.json",
        &json!({"owner":enabled_owner,"child":enabled_utility}),
    )?;
    Ok(())
}

pub(super) fn modal(f: &mut Fixture) -> Result<()> {
    let parent_before_modal = metadata(&state(f, 0, 0, Expected::Enabled)?)?;
    f.command(0, "modal", 1, 1)?;
    f.relation_wait("actual X11 modal", |r| r["modal"] == true, 0, 1)?;
    let suspended_parent = wait("observed parent modal suspension revision", || {
        let parent = state(f, 0, 0, Expected::Pending)?;
        let p = metadata(&parent)?;
        Ok((p["revision"] != parent_before_modal["revision"]
            && p["reason"] == "modal-owner-suspended")
            .then_some(p))
    })?;
    save(
        "projection-modal-readiness.json",
        &json!({"before":parent_before_modal,"suspended":suspended_parent}),
    )?;
    Ok(())
}

pub(super) fn refuse_modal(f: &mut Fixture) -> Result<()> {
    let utility = state(f, 0, 1, Expected::Pending)?;
    refuse(
        f,
        &request(&utility, true)?,
        "Projection unavailable",
        "modal-x11-refusal",
    )?;
    f.focus(0, 0, Some((0, 1)))?;
    f.type_only(0, 1, &[(0, 0), (1, 0)])?;
    state(f, 0, 1, Expected::Pending)?;
    Ok(())
}

pub(super) fn detach(f: &mut Fixture) -> Result<()> {
    f.command(0, "modal", 1, 0)?;
    f.relation_wait("actual X11 unmodal", |r| r["modal"] == false, 0, 1)?;
    state(f, 0, 0, Expected::Enabled)?;
    state(f, 0, 1, Expected::Enabled)?;
    f.command(0, "parent", 1, 0)?;
    f.relation_wait(
        "actual X11 independent child",
        |r| r["parent"].is_null(),
        0,
        1,
    )?;
    state(f, 0, 1, Expected::Enabled)?;
    f.checks.push("Known owned family waits for child's own explicit native intent without inheriting flags; modal \
        suspension retains both flags, refuses ON without topology mutation and permits real global modal activation; \
        unmodal/unparent retain independent intent");
    Ok(())
}

pub(super) fn stale(f: &mut Fixture) -> Result<()> {
    let fresh = state(f, 0, 0, Expected::Enabled)?;
    require(
        metadata(&fresh)?["revision"] != "18446744073709551615",
        "Stale revision negative has no distinct witness",
    )?;
    let mut stale = fresh.clone();
    stale["lumen_all_desktops"]["revision"] = json!("18446744073709551615");
    refuse(
        f,
        &request(&stale, false)?,
        "Projection witness unavailable",
        "stale-x11-clear",
    )?;
    apply(f, &fresh, false)?;
    Ok(())
}

pub(super) fn clear(f: &mut Fixture, first: &Value, origin: &Value) -> Result<()> {
    let cleared = state(f, 0, 0, Expected::Disabled)?;
    state(f, 0, 1, Expected::Enabled)?;
    require(
        metadata(&cleared)?["origin_workspace"] == origin["origin_workspace"]
            && cleared["pid"] == first["pid"]
            && cleared["window"] == first["window"],
        "Checked clear lost origin or identity",
    )?;
    f.focus(0, 0, None)?;
    f.type_only(0, 0, &[(1, 0), (0, 1)])?;
    f.checks.push("Stale X11 revision clear is refused with full tree unchanged; fresh exact clear preserves live \
        identity and ordinary origin focus/key routing");
    Ok(())
}
