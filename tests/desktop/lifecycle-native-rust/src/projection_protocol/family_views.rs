use super::*;

pub(super) fn focus_owner(f: &mut Fixture, id: u64) -> Result<(Value, Value)> {
    request(f, &operation(&view(f, id)?, true)?, None)?;
    request(f, "workspace 3", None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    let before = f.tree()?;
    let owner_before = view(f, id)?;
    require(
        owner_before["lumen_all_desktops"]["projected"] == true,
        "Family fixture requires foreground off-origin projection",
    )?;
    Ok((before, owner_before))
}

pub(super) fn present_modal(
    f: &mut Fixture,
    client: usize,
    id: u64,
    log: &std::path::Path,
    (before, owner_before): (&Value, &Value),
) -> Result<(Value, Value, Value)> {
    send(f, client, log, "modal", "foreground-family-modal")?;
    let child = wait("real owned modal mapped", || {
        Ok(nodes(f)?
            .into_iter()
            .find(|n| n["name"] == "Projection protocol 1"))
    })?;
    wait_true("modal owner suspension published", || {
        Ok(view(f, id)?["lumen_all_desktops"]["supported"] == false)
    })?;
    let owner = view(f, id)?;
    let current = current_workspace(f)?;
    save(
        &f.options.output.join("foreground-modal-family.json"),
        &json!({"before":before,"after":f.tree()?,"ownerBefore":owner_before,
            "owner":owner,"child":child,"currentWorkspace":current,"focus":focused(f)?,"client":rows(log)?}),
    )?;
    Ok((child, owner, current))
}

pub(super) fn verify_owner(child: &Value, owner: &Value, current: &Value) -> Result<()> {
    require(
        owner["lumen_all_desktops"]["origin_workspace"]
            == child["lumen_all_desktops"]["origin_workspace"],
        "Foreground modal split from retained owner origin",
    )?;
    require(
        current["name"] == owner["lumen_all_desktops"]["origin_workspace"]["name"],
        "Foreground modal owner is not usable on current origin Space",
    )?;
    Ok(())
}

pub(super) fn refuse_modal(f: &mut Fixture, child: &Value) -> Result<u64> {
    let child_id = child["id"].as_u64().ok_or("Modal child identity")?;
    let modal_before = f.tree()?;
    request(
        f,
        &operation(&view(f, child_id)?, true)?,
        Some("Projection unavailable"),
    )?;
    save(
        &f.options.output.join("modal-direct-refusal.json"),
        &json!({"before":modal_before,"after":f.tree()?}),
    )?;
    require(
        modal_before == f.tree()?,
        "Modal direct flag refusal changed family",
    )?;
    Ok(child_id)
}

pub(super) fn present_owned(
    f: &mut Fixture,
    client: usize,
    log: &std::path::Path,
    id: u64,
    child_id: u64,
) -> Result<(u64, Value)> {
    send(f, client, log, "unmodal", "family-modal-close")?;
    wait_true("modal child retired", || {
        Ok(!nodes(f)?.iter().any(|n| n["id"] == child_id))
    })?;
    request(f, "workspace 3", None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    send(f, client, log, "owned", "foreground-nonmodal-child")?;
    let owned = wait("real nonmodal pending child", || {
        Ok(nodes(f)?.into_iter().find(|n| {
            n["name"] == "Projection protocol 1"
                && n["lumen_all_desktops"]["reason"] == "owned-family-pending"
        }))
    })?;
    let owned_id = owned["id"].as_u64().ok_or("Owned child id")?;
    Ok((owned_id, owned))
}

pub(super) fn pending(f: &mut Fixture, id: u64, owned: &Value) -> Result<()> {
    let owner_pending = view(f, id)?;
    save(
        &f.options.output.join("nonmodal-direct-pending.json"),
        &json!({"owner":owner_pending,"child":owned,"tree":f.tree()?}),
    )?;
    require(
        owner_pending["lumen_all_desktops"]["reason"] == "owned-family-pending"
            && owned["lumen_all_desktops"]["enabled"] == false
            && owner_pending["lumen_all_desktops"]["origin_workspace"]
                == owned["lumen_all_desktops"]["origin_workspace"],
        "Nonmodal family must retain origin without inheriting child intent",
    )?;
    Ok(())
}

pub(super) fn project_pair(f: &mut Fixture, id: u64, owned_id: u64) -> Result<()> {
    request(f, &operation(&view(f, owned_id)?, true)?, None)?;
    request(f, "workspace 3", None)?;
    for member in [id, owned_id] {
        let node = view(f, member)?;
        save(
            &f.options
                .output
                .join(format!("family-enabled-{member}.json")),
            &node,
        )?;
        require(
            node["lumen_all_desktops"]["projected"] == true && node["visible"] == true,
            "Explicitly enabled nonmodal member did not project with its family",
        )?;
    }
    Ok(())
}

pub(super) fn clear(f: &mut Fixture, id: u64, owned_id: u64) -> Result<(Value, Value)> {
    request(f, &format!("[con_id={owned_id}] focus"), None)?;
    require(
        current_workspace(f)?["name"] == "3" && focused(f)? == owned_id,
        "Nonmodal projected child activation jumped origin",
    )?;
    let before_clear = view(f, id)?;
    request(f, &operation(&view(f, owned_id)?, false)?, None)?;
    let after_clear = view(f, id)?;
    save(
        &f.options.output.join("family-direct-clear.json"),
        &json!({"beforeOwner":before_clear,"afterOwner":after_clear,"child":view(f, owned_id)?,"tree":f.tree()?}),
    )?;
    Ok((before_clear, after_clear))
}

pub(super) fn verify_clear(
    f: &mut Fixture,
    before_clear: &Value,
    after_clear: &Value,
) -> Result<()> {
    require(
        after_clear["lumen_all_desktops"]["enabled"] == true
            && after_clear["lumen_all_desktops"]["reason"] == "owned-family-pending"
            && after_clear["lumen_all_desktops"]["revision"]
                != before_clear["lumen_all_desktops"]["revision"],
        "Child clear must retain owner direct intent and invalidate family witness",
    )?;
    let focused_after_clear = view(f, focused(f)?)?;
    save(
        &f.options.output.join("family-clear-focus-continuity.json"),
        &json!({"focused":focused_after_clear,"current":current_workspace(f)?,"tree":f.tree()?}),
    )?;
    require(
        focused_after_clear["visible"] == true,
        "Explicit family clear left focused view invisible on inactive origin",
    )?;
    Ok(())
}
