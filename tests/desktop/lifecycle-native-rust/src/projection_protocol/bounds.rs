use super::*;

pub(super) fn extend(
    f: &mut Fixture,
    client: usize,
    id: u64,
    log: &std::path::Path,
    pid: u32,
) -> Result<()> {
    let mut previous_id = id;
    for index in 1..16 {
        send(f, client, log, "extend", &format!("known-chain-{index}"))?;
        previous_id = wait("real mapped chain parent identity", || {
            Ok(nodes(f)?
                .into_iter()
                .find(|n| {
                    n["pid"] == pid
                        && n["name"] == format!("Projection protocol {index}")
                        && n["lumen_relationships"]["parent_supported"] == true
                        && n["lumen_relationships"]["parent"] == previous_id
                })
                .and_then(|n| n["id"].as_u64()))
        })?;
    }
    Ok(())
}

pub(super) fn collect(f: &mut Fixture, pid: u32) -> Result<Vec<Value>> {
    let members = wait("sixteen real nonmodal family views", || {
        let rows: Vec<_> = nodes(f)?.into_iter().filter(|n| n["pid"] == pid).collect();
        Ok((rows.len() == 16).then_some(rows))
    })?;
    for member in &members {
        let member_id = member["id"].as_u64().ok_or("Bounded family id")?;
        request(f, &operation(&view(f, member_id)?, true)?, None)?;
    }
    Ok(members)
}

pub(super) fn verify_members(f: &mut Fixture, members: &[Value]) -> Result<Value> {
    request(f, "workspace 3", None)?;
    let before = f.tree()?;
    for member in members {
        let current = view(f, member["id"].as_u64().ok_or("Member id")?)?;
        require(
            current["lumen_all_desktops"]["supported"] == true
                && current["lumen_all_desktops"]["projected"] == true,
            "Exactly16 known direct family members must remain eligible",
        )?;
    }
    Ok(before)
}

pub(super) fn raise(f: &mut Fixture, id: u64, members: &[Value], before: &Value) -> Result<Value> {
    let revision = view(f, id)?["lumen_all_desktops"]["revision"].clone();
    for member in members.iter().take(3) {
        request(f, &format!("[con_id={}] focus", member["id"]), None)?;
    }
    let raised = f.tree()?;
    save(
        &f.options.output.join("family-raise-order.json"),
        &json!({"before":before,"after":raised,"root":view(f,id)?,"revision":revision}),
    )?;
    require(
        view(f, id)?["lumen_all_desktops"]["revision"] == revision,
        "Ordinary raises must not revise unchanged family membership",
    )?;
    Ok(raised)
}

pub(super) fn overflow(
    f: &mut Fixture,
    client: usize,
    log: &std::path::Path,
    pid: u32,
    id: u64,
    raised: &Value,
) -> Result<Value> {
    send(f, client, log, "extend17", "known17-overflow")?;
    let overflow = wait("seventeenth real family member", || {
        Ok(nodes(f)?
            .into_iter()
            .find(|n| n["pid"] == pid && n["name"] == "Projection protocol 16"))
    })?;
    let after = f.tree()?;
    save(
        &f.options.output.join("family-overflow.json"),
        &json!({"before":raised,"after":after,"overflow":overflow,"root":view(f,id)?,"current":current_workspace(f)?,
                "focus":focused(f)?}),
    )?;
    Ok(overflow)
}

pub(super) fn verify_overflow(
    f: &mut Fixture,
    id: u64,
    origin: &Value,
    overflow: &Value,
) -> Result<()> {
    require(
        view(f, id)?["lumen_all_desktops"]["reason"] == "owned-family-bounds"
            && overflow["lumen_all_desktops"]["reason"] == "owned-family-bounds"
            && overflow["lumen_all_desktops"]["enabled"] == false
            && overflow["lumen_all_desktops"]["origin_workspace"] == *origin
            && current_workspace(f)?["name"] == origin["name"]
            && view(f, focused(f)?)?["visible"] == true,
        "Over-bound family must refuse projection while retaining usable same origin",
    )?;
    Ok(())
}

pub(super) fn refuse_overflow(f: &mut Fixture, overflow: &Value) -> Result<()> {
    let overflow_id = overflow["id"].as_u64().ok_or("Overflow id")?;
    let refusal_before = f.tree()?;
    request(
        f,
        &operation(&view(f, overflow_id)?, true)?,
        Some("Projection unavailable"),
    )?;
    save(
        &f.options.output.join("family-overflow-refusal.json"),
        &json!({"before":refusal_before,"after":f.tree()?}),
    )?;
    require(
        refusal_before == f.tree()?,
        "Over-bound direct intent changed native family",
    )?;
    Ok(())
}
