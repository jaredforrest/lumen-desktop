use super::*;

pub(super) fn probe(f: &mut Fixture) -> Result<(bool, Value)> {
    let (status, raw) = f.call(&["-r", "-t", "get_version"])?;
    require(status.success(), "Missing actual version receipt")?;
    let version: Value = serde_json::from_str(&raw)?;
    save("projection-version.json", &version)?;
    let native = match version.pointer("/lumen_capabilities/all_desktops_projection") {
        None => false,
        Some(v) if v.as_u64() == Some(1) => true,
        _ => return Err(fail("Unsupported projection capability")),
    };
    f.focus(0, 0, None)?;
    f.type_only(0, 0, &[(1, 0)])?;
    let first = f.mapped(0, 0)?;
    Ok((native, first))
}

pub(super) fn old_role(f: &mut Fixture, native: bool, first: &Value) -> Result<bool> {
    let old_role = native
        && first["pid"].as_u64() == Some(u64::from(f.clients[0].child.id()))
        && first["lumen_all_desktops"]["enabled"] == false
        && first["lumen_all_desktops"]["supported"] == false
        && first["lumen_all_desktops"]["reason"] == "native-view-required";
    Ok(old_role)
}

pub(super) fn require_legacy(
    f: &mut Fixture,
    Provider { native, old_role }: Provider,
    first: &Value,
) -> Result<()> {
    if old_role {
        metadata(first)?;
        require(
            f.clients[0].state()?["xres"] == true,
            "Older role compatibility requires actual XRes ownership",
        )?;
    } else {
        require(
            first.get("lumen_all_desktops").is_none(),
            "Absent provider capability with unexplained native metadata",
        )?;
    }
    save(
        "projection-legacy-role.json",
        &json!({"capabilityPresent":native,"olderRole":old_role,"native":first}),
    )?;
    Ok(())
}

pub(super) fn sticky(f: &mut Fixture, first: &Value) -> Result<()> {
    f.ipc(&format!("[con_id={}] sticky enable", i(first, "id")?))?;
    f.ipc("workspace 2")?;
    f.focus(0, 0, None)?;
    f.type_only(0, 0, &[(1, 0)])?;
    let after = f.mapped(0, 0)?;
    require(
        after["sticky"] == true
            && after["id"] == first["id"]
            && after["pid"] == first["pid"]
            && after["window"] == first["window"],
        "Legacy sticky compatibility changed identity",
    )?;
    f.ipc(&format!("[con_id={}] sticky disable", i(first, "id")?))?;
    f.checks.push("Genuine legacy provider (absent capability or exact known-PID older native-view-required role) \
        retains floating sticky movement and exact physical key recipient; raw version and role metadata remain \
        recorded");
    Ok(())
}

pub(super) fn unknown_pid(f: &mut Fixture) -> Result<()> {
    let node = state(f, 0, 0, Expected::Unsupported)?;
    require(
        node["pid"] == 0 && f.clients[0].state()?["xres"] == false,
        "Unknown XRes PID became trusted",
    )?;
    refuse(
        f,
        &request(&node, true)?,
        "Projection unavailable",
        "unknown-xres-refusal",
    )?;
    f.type_only(0, 0, &[(1, 0)])?;
    f.checks.push("Actual XRes-disabled native provider refuses projection without mutating topology while ordinary \
        X11 focus and key input remain usable");
    Ok(())
}

pub(super) fn verify_owner(f: &mut Fixture, first: &Value) -> Result<()> {
    require(
        first["pid"].as_u64() == Some(u64::from(f.clients[0].child.id()))
            && f.clients[0].state()?["xres"] == true,
        "Native X11 projection did not use actual XRes owner",
    )?;
    Ok(())
}
