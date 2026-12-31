use super::*;

pub(super) fn reject_stale(f: &mut Fixture, id: u64) -> Result<()> {
    let stable = view(f, id)?;
    for (field, replacement) in [
        (2, "ffffffffffffffffffffffffffffffff"),
        (3, "1"),
        (4, "18446744073709551615"),
        (5, "18446744073709551615"),
    ] {
        let operation = operation(&stable, false)?;
        let mut words = operation
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        words[field] = replacement.into();
        let before = f.tree()?;
        request(f, &words.join(" "), Some("Projection witness unavailable"))?;
        let after = f.tree()?;
        save(
            &f.options.output.join(format!("wrong-witness-{field}.json")),
            &json!({"before":before,"after":after}),
        )?;
        require(
            before == after,
            "Invalid typed projection witness mutated native state",
        )?;
    }
    Ok(())
}

pub(super) fn capture(f: &mut Fixture, id: u64, other: u64) -> Result<(Vec<u8>, Value, u64)> {
    let tree = f.tree()?;
    let source = view(f, other)?;
    let target = view(f, id)?;
    let packet = lumen_window_policy::guard::packet(
        &tree,
        &json!({"kind":"native","conId":other,"foreignId":source["foreign_toplevel_identifier"]}),
        &target,
        &[json!({"op":"focus","conId":id})],
    )?;
    let revision = target["lumen_all_desktops"]["revision"]
        .as_str()
        .ok_or("Revision")?
        .parse::<u64>()?;
    Ok((packet, target, revision))
}

pub(super) fn toggle(
    f: &mut Fixture,
    id: u64,
    target: &Value,
    revision: u64,
    packet: &[u8],
) -> Result<()> {
    request(f, &operation(target, false)?, None)?;
    request(f, &operation(&view(f, id)?, true)?, None)?;
    require(
        view(f, id)?["lumen_all_desktops"]["revision"]
            .as_str()
            .ok_or("Revision")?
            .parse::<u64>()?
            > revision,
        "Projection on/off ABA did not advance revision",
    )?;
    guard_rejected(f, packet, "projection-aba-guard")?;
    Ok(())
}

pub(super) fn refocus(f: &mut Fixture, id: u64, other: u64) -> Result<()> {
    let tree = f.tree()?;
    let source = view(f, other)?;
    let fresh = lumen_window_policy::guard::packet(
        &tree,
        &json!({"kind":"native","conId":other,"foreignId":source["foreign_toplevel_identifier"]}),
        &view(f, id)?,
        &[json!({"op":"focus","conId":id})],
    )?;
    request(f, &lumen_window_policy::guard::command(&fresh)?, None)?;
    require(
        focused(f)? == id && current_workspace(f)?["name"] == "2",
        "Fresh exact projection guard did not focus on effective Space",
    )?;
    Ok(())
}

pub(super) fn fullscreen(f: &mut Fixture, id: u64) -> Result<(Value, Value)> {
    let before_fullscreen = f.tree()?;
    request(f, &format!("[con_id={id}] lumen_window fullscreen"), None)?;
    wait_true(
        "projected fullscreen deliberately activates retained origin and stays usable",
        || {
            Ok(view(f, id)?["fullscreen_mode"] == 1
                && view(f, id)?["visible"] == true
                && focused(f)? == id
                && current_workspace(f)?["name"] == "1")
        },
    )?;
    let fullscreen = f.tree()?;
    Ok((before_fullscreen, fullscreen))
}

pub(super) fn exit_fullscreen(f: &mut Fixture, id: u64) -> Result<()> {
    request(f, &format!("[con_id={id}] lumen_window fullscreen"), None)?;
    wait_true("fullscreen exit retains native projected identity", || {
        Ok(view(f, id)?["fullscreen_mode"] == 0
            && view(f, id)?["lumen_all_desktops"]["enabled"] == true
            && view(f, id)?["visible"] == true)
    })?;
    Ok(())
}

pub(super) fn check_structure(
    f: &mut Fixture,
    origin: &Value,
    initial: &Value,
    before_fullscreen: &Value,
    fullscreen: &Value,
) -> Result<()> {
    let restored = nodes(f)?
        .into_iter()
        .find(|node| node["id"] == origin["id"])
        .ok_or("Origin after fullscreen")?;
    save(
        &f.options.output.join("fullscreen-transition.json"),
        &json!({"before":before_fullscreen,"fullscreen":fullscreen,"after":f.tree()?,"initialStructure":initial,
                "restoredStructure":structural(&restored)}),
    )?;
    require(
        structural(&restored) == *initial,
        "Fullscreen transition corrupted retained origin slot/ratios",
    )?;
    Ok(())
}

pub(super) fn resume(f: &mut Fixture, id: u64) -> Result<()> {
    request(f, "workspace 2", None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    wait_true("projection resumes after fullscreen exit", || {
        Ok(current_workspace(f)?["name"] == "2" && view(f, id)?["visible"] == true)
    })?;
    Ok(())
}
