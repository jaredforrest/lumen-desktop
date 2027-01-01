use super::*;

pub(super) fn save(name: &str, value: &Value) -> Result<()> {
    fs::write(
        Path::new("/artifacts").join(name),
        serde_json::to_vec_pretty(value)?,
    )?;
    Ok(())
}
pub(super) fn decimal(value: &Value, positive: bool) -> bool {
    value.as_str().is_some_and(|s| {
        s.len() <= 20
            && s.parse::<u64>()
                .is_ok_and(|n| (!positive || n > 0) && n.to_string() == s)
    })
}
pub(super) fn metadata(node: &Value) -> Result<Value> {
    let p = &node["lumen_all_desktops"];
    require(
        p.as_object().is_some_and(|o| o.len() == 10)
            && [
                "version",
                "enabled",
                "supported",
                "projected",
                "reason",
                "revision",
                "origin_workspace",
                "origin_output",
                "effective_workspace",
                "effective_output",
            ]
            .iter()
            .all(|key| p.get(*key).is_some())
            && p["version"] == 1
            && ["enabled", "supported", "projected"]
                .iter()
                .all(|key| p[*key].is_boolean())
            && (p["reason"].is_null() || p["reason"].as_str().is_some_and(|s| s.len() <= 256))
            && decimal(&p["revision"], false),
        format!("Invalid projection metadata: {p}"),
    )?;
    placements(p)?;

    Ok(p.clone())
}
pub(super) fn state(
    f: &mut Fixture,
    who: usize,
    index: usize,
    expected: Expected,
) -> Result<Value> {
    let (enabled, supported) = match expected {
        Expected::Enabled => (true, true),
        Expected::Disabled => (false, true),
        Expected::Pending => (true, false),
        Expected::Unsupported => (false, false),
    };
    let result = wait("actual X11 projection state", || {
        let node = f.mapped(who, index)?;
        let p = metadata(&node)?;
        Ok((p["enabled"] == enabled && p["supported"] == supported).then_some(node))
    });
    if result.is_err() {
        save("projection-failure-tree.json", &f.tree()?)?;
        save(
            "projection-failure-state.json",
            &json!({"client":who,"slot":index,"enabled":enabled,"supported":supported}),
        )?;
    }
    result
}
pub(super) fn request(node: &Value, enabled: bool) -> Result<String> {
    let p = metadata(node)?;
    let foreign = node["foreign_toplevel_identifier"]
        .as_str()
        .ok_or("Missing X11 foreign identity")?;
    require(
        foreign.len() == 32
            && foreign
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "Invalid X11 foreign identity",
    )?;
    Ok(format!(
        "lumen_projection {} {foreign} {} {} {} {} {}",
        i(node, "id")?,
        i(node, "pid")?,
        p["origin_workspace"]["id"]
            .as_str()
            .ok_or("Missing origin workspace")?,
        p["origin_output"]["id"]
            .as_str()
            .ok_or("Missing origin output")?,
        p["revision"]
            .as_str()
            .ok_or("Missing projection revision")?,
        if enabled { "on" } else { "off" }
    ))
}
pub(super) fn apply(f: &Fixture, node: &Value, enabled: bool) -> Result<()> {
    let response = f.ipc(&request(node, enabled)?)?;
    require(
        response
            .as_array()
            .is_some_and(|rows| rows.len() == 1 && rows[0]["success"] == true),
        "Native projection did not acknowledge exact command",
    )
}
pub(super) fn refuse(f: &Fixture, command: &str, expected: &str, label: &str) -> Result<()> {
    let before = f.tree()?;
    let (status, raw) = f.call(&["-r", command])?;
    let receipt: Value = serde_json::from_str(&raw)?;
    let after = f.tree()?;
    save(
        &format!("{label}.json"),
        &json!({"command":command,"status":status.code(),"receipt":receipt,"before":before,"after":after}),
    )?;
    require(
        status.code() == Some(2)
            && receipt.as_array().is_some_and(|rows| {
                rows.len() == 1
                    && rows[0]["success"] == false
                    && rows[0]["parse_error"] == true
                    && rows[0]["error"] == expected
            }),
        "Wrong native refusal receipt",
    )?;
    require(
        before == after,
        "Rejected native projection mutated the full tree",
    )
}
pub(super) fn current(f: &Fixture) -> Result<String> {
    let (status, raw) = f.call(&["-r", "-t", "get_workspaces"])?;
    require(status.success(), "Current workspace query failed")?;
    let rows: Value = serde_json::from_str(&raw)?;
    rows.as_array()
        .and_then(|rows| rows.iter().find(|row| row["focused"] == true))
        .and_then(|row| row["name"].as_str())
        .map(str::to_owned)
        .ok_or_else(|| fail("No focused workspace"))
}
pub(super) fn identity(node: &Value) -> Value {
    json!({"id":node["id"],"pid":node["pid"],"xid":node["window"],"foreign":node["foreign_toplevel_identifier"],
            "rect":node["rect"]})
}
pub(super) fn client_fullscreen(f: &mut Fixture, value: bool) -> Result<()> {
    let before = f.clients[0].state()?["windows"][0]["stateUpdates"]
        .as_u64()
        .ok_or("Missing actual property sequence")?;
    f.command(0, "fullscreen", 0, i64::from(value))?;
    wait("actual WM fullscreen property response", || {
        let state = f.clients[0].state()?;
        Ok((state["windows"][0]["stateUpdates"]
            .as_u64()
            .is_some_and(|n| n > before)
            && state["windows"][0]["fullscreen"] == value)
            .then_some(()))
    })
}

fn placements(p: &Value) -> Result<()> {
    for key in [
        "origin_workspace",
        "origin_output",
        "effective_workspace",
        "effective_output",
    ] {
        let place = &p[key];
        require(
            place.is_null()
                || (place.as_object().is_some_and(|o| o.len() == 2)
                    && decimal(&place["id"], true)
                    && place["name"].as_str().is_some_and(|s| {
                        !s.is_empty() && s.len() <= 4096 && !s.chars().any(char::is_control)
                    })),
            "Invalid native projection placement",
        )?;
    }
    if p["supported"] == true {
        require(
            [
                "origin_workspace",
                "origin_output",
                "effective_workspace",
                "effective_output",
            ]
            .iter()
            .all(|key| p[*key].is_object())
                && p["origin_output"] == p["effective_output"]
                && p["projected"] == (p["origin_workspace"] != p["effective_workspace"]),
            "Inconsistent native projection scope",
        )?;
    }
    Ok(())
}
