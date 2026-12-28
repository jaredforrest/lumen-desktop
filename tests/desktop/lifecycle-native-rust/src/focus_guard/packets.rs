use super::*;

pub(super) fn malformed(f: &mut Fixture, a: &Value) -> Result<()> {
    let current = captured(f, &a["id"], &[], true)?;
    for (label, packet) in [
        ("truncated", current[..current.len() - 1].to_vec()),
        ("trailing", {
            let mut p = current.clone();
            p.push(0);
            p
        }),
        ("unknown-version", {
            let mut p = current.clone();
            p[3] = b'9';
            p
        }),
        ("unknown-source", {
            let mut p = current.clone();
            p[4] = 2;
            p
        }),
        ("nul-source-identifier", {
            let mut p = current.clone();
            p[21] = 0;
            p
        }),
        ("unknown-operation", {
            let mut p = current.clone();
            let offset = *action_offsets(&p).last().ok_or("Focus action missing")?;
            p[offset] = 99;
            p
        }),
    ] {
        dispatch(f, &packet, false, label)?;
    }
    Ok(())
}

pub(super) fn bad_tokens(f: &mut Fixture) -> Result<()> {
    for (label, token) in [
        ("invalid-hex", "0z0z0z0z".to_owned()),
        ("odd-hex", "012345678".to_owned()),
        ("oversize-token", "0".repeat(guard::MAX_BYTES * 2 + 2)),
    ] {
        let before = focused(&f.tree()?)?["id"].clone();
        let reply = rpc(f, 0, &format!("lumen_focus_guard {token}"))?;
        save(
            &f.options.output.join(format!("guard-{label}.json")),
            &json!({"tokenBytes":token.len(),"reply":reply,"tree":f.tree()?}),
        )?;
        require(
            reply[0]["success"] == false
                && reply[0]["error"]
                    .as_str()
                    .is_some_and(|e| e.starts_with("LFG_REJECTED:")),
            "Malformed token was not rejected before dispatch",
        )?;
        require(
            focused(&f.tree()?)?["id"] == before,
            "Malformed token changed focus",
        )?;
    }
    Ok(())
}

pub(super) fn workspace_change(f: &mut Fixture, a: &Value, other: &Value) -> Result<()> {
    let moved = captured(f, &a["id"], &[], true)?;
    yes(
        f,
        &format!("[con_id={}] move container to workspace 2", a["id"]),
    )?;
    dispatch(f, &moved, false, "workspace-topology-race")?;
    yes(
        f,
        &format!("[con_id={}] move container to workspace 1", a["id"]),
    )?;
    focus(f, &other["id"])?;
    Ok(())
}

pub(super) fn prepare_group(
    f: &mut Fixture,
    a: &Value,
    replacement: &Value,
    other: &Value,
) -> Result<[i64; 2]> {
    for (id, label) in [(&a["id"], "a"), (&replacement["id"], "b")] {
        yes(f, &format!("[con_id={id}] lumen_window hide"))?;
        save(
            &f.options.output.join(format!("hidden-{label}.json")),
            &f.tree()?,
        )?;
    }
    focus(f, &other["id"])?;
    let group = [
        a["id"].as_i64().unwrap(),
        replacement["id"].as_i64().unwrap(),
    ];
    Ok(group)
}

pub(super) fn reject_duplicate(f: &mut Fixture, a: &Value, group: [i64; 2]) -> Result<Vec<u8>> {
    let valid = captured(f, &a["id"], &group, true)?;
    let offsets = action_offsets(&valid);
    require(offsets.len() >= 3, "Missing group unhide actions")?;
    let mut duplicate = valid.clone();
    let first = valid[offsets[0] + 1..offsets[1]].to_vec();
    let second_end = offsets[1] + 1 + witness_len(&valid, offsets[1] + 1);
    duplicate.splice(offsets[1] + 1..second_end, first);
    dispatch(f, &duplicate, false, "duplicate-unhide")?;
    require(
        node(f, "Relationship 0")?["lumen_state"]["hidden"] == true
            && node(f, "Relationship 1")?["lumen_state"]["hidden"] == true,
        "Invalid final action partially unhid group",
    )?;
    Ok(valid)
}

pub(super) fn accept_group(f: &mut Fixture, valid: Vec<u8>) -> Result<()> {
    dispatch(f, &valid, true, "positive-group-unhide")?;
    require(
        node(f, "Relationship 0")?["lumen_state"]["hidden"] == false
            && node(f, "Relationship 1")?["lumen_state"]["hidden"] == false,
        "Group unhide not preserved",
    )?;
    Ok(())
}

pub(super) fn minimize(f: &mut Fixture, a: &Value, other: &Value) -> Result<()> {
    yes(f, &format!("[con_id={}] lumen_window minimize", a["id"]))?;
    focus(f, &other["id"])?;
    let minimized = captured(f, &a["id"], &[], true)?;
    dispatch(f, &minimized, true, "positive-minimized")?;
    require(
        focused(&f.tree()?)?["id"] == a["id"],
        "Minimized target not restored",
    )?;
    Ok(())
}

pub(super) fn switch_spaces(f: &mut Fixture, a: &Value, other: &Value) -> Result<()> {
    yes(
        f,
        &format!("[con_id={}] move container to workspace 2", a["id"]),
    )?;
    focus(f, &other["id"])?;
    let restricted = captured(f, &a["id"], &[], false)?;
    dispatch(f, &restricted, true, "positive-space-restriction")?;
    require(
        focused(&f.tree()?)?["id"] == other["id"],
        "Restricted activation switched spaces",
    )?;
    let permitted = captured(f, &a["id"], &[], true)?;
    dispatch(f, &permitted, true, "positive-space-switch")?;
    require(
        focused(&f.tree()?)?["id"] == a["id"],
        "Permitted activation did not switch spaces",
    )?;
    Ok(())
}
