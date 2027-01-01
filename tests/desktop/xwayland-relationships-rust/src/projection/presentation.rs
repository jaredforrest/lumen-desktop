use super::*;

pub(super) fn enable(f: &mut Fixture) -> Result<(Value, Value, Value)> {
    let first = state(f, 0, 0, Expected::Disabled)?;
    let origin = metadata(&first)?;
    let retained = identity(&first);
    apply(f, &first, true)?;
    state(f, 0, 0, Expected::Enabled)?;
    let second = f.mapped(1, 0)?;
    f.ipc(&format!(
        "[con_id={}] move container to workspace 2",
        i(&second, "id")?
    ))?;
    f.ipc("workspace 2")?;
    Ok((first, origin, retained))
}

pub(super) fn verify(f: &mut Fixture, origin: &Value, retained: &Value) -> Result<()> {
    let projected = wait("X11 effective workspace two", || {
        let node = state(f, 0, 0, Expected::Enabled)?;
        let p = metadata(&node)?;
        Ok((p["effective_workspace"]["name"] == "2" && p["projected"] == true).then_some(node))
    })?;
    require(
        identity(&projected) == *retained
            && metadata(&projected)?["origin_workspace"] == origin["origin_workspace"],
        "X11 projection rewrote structural identity/frame/origin",
    )?;
    require(
        f.location(0, 0)?.as_deref() == origin["origin_workspace"]["name"].as_str(),
        "X11 structural workspace changed",
    )?;
    f.focus(0, 0, None)?;
    require(current(f)? == "2", "Projected X11 focus jumped to origin")?;
    f.type_only(0, 0, &[(1, 0)])?;
    save("projection-effective.json", &projected)?;
    f.checks.push("Managed X11 XRes PID, XID and foreign identity retain structural frame/origin while effective \
        workspace changes; actual focus and physical input stay on current desktop");
    Ok(())
}

pub(super) fn fullscreen(f: &mut Fixture, origin: &Value) -> Result<()> {
    client_fullscreen(f, true)?;
    let suspended = state(f, 0, 0, Expected::Pending)?;
    require(
        suspended["fullscreen_mode"] == 1
            && current(f)?
                == origin["origin_workspace"]["name"]
                    .as_str()
                    .ok_or("Missing origin")?,
        "Foreground X11 fullscreen did not activate retained origin and suspend projection",
    )?;
    f.type_only(0, 0, &[(1, 0)])?;
    client_fullscreen(f, false)?;
    state(f, 0, 0, Expected::Enabled)?;
    Ok(())
}

pub(super) fn background(f: &mut Fixture) -> Result<(Value, Value)> {
    f.ipc("workspace 2")?;
    f.focus(1, 0, None)?;
    f.type_only(1, 0, &[(0, 0)])?;
    let before = f.tree()?;
    let property_before = f.clients[0].state()?["windows"][0]["stateUpdates"]
        .as_u64()
        .ok_or("Missing property sequence")?;
    f.command(0, "fullscreen", 0, 1)?;
    wait("acknowledged background fullscreen refusal", || {
        let state = f.clients[0].state()?;
        Ok((state["windows"][0]["stateUpdates"]
            .as_u64()
            .is_some_and(|n| n > property_before)
            && state["windows"][0]["fullscreen"] == false)
            .then_some(()))
    })?;
    let after = f.tree()?;
    Ok((before, after))
}

pub(super) fn check_background(f: &mut Fixture, before: &Value, after: &Value) -> Result<()> {
    save(
        "projection-background-fullscreen.json",
        &json!({"before":before,"after":after,"client":f.clients[0].state()?}),
    )?;
    require(
        *before == *after && current(f)? == "2" && f.focused(1, 0)?,
        "Background X11 fullscreen refusal mutated topology or focus",
    )?;
    f.type_only(1, 0, &[(0, 0)])?;
    f.checks.push("Real acknowledged EWMH fullscreen enters retained origin only for focused projected X11; suspension \
        keeps usable input, exit restores eligibility, background request reasserts false property with full tree \
        unchanged");
    Ok(())
}
