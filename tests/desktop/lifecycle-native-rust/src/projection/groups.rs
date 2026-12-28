use super::*;

pub(super) fn join(f: &mut Fixture, id: u64, owned: &[Value]) -> Result<(u64, u64)> {
    let other = owned
        .iter()
        .find(|node| node["id"] != id)
        .and_then(|node| node["id"].as_u64())
        .ok_or("Second owned view")?;
    request(f, &operation(&view(f, other)?, true)?, None)?;
    group(f, "on")?;
    let groups = f.tree()?["window_groups"]["groups"]
        .as_array()
        .ok_or("Group rows")?
        .clone();
    let group_id = groups
        .iter()
        .find(|g| {
            g["members"]
                .as_array()
                .is_some_and(|members| members.iter().any(|m| m["id"] == id))
        })
        .and_then(|g| g["id"].as_u64())
        .ok_or("Owned target group")?;
    group(
        f,
        &format!(
            "add {group_id} {other} {}",
            view(f, other)?["pid"].as_u64().ok_or("Owned PID")?
        ),
    )?;
    Ok((other, group_id))
}

pub(super) fn verify_group(f: &mut Fixture, id: u64, other: u64, group_id: u64) -> Result<()> {
    require(
        f.tree()?["window_groups"]["groups"]
            .as_array()
            .is_some_and(|groups| {
                groups.iter().any(|g| {
                    g["id"] == group_id
                        && g["members"].as_array().is_some_and(|members| {
                            members.len() == 2
                                && members.iter().any(|m| m["id"] == id)
                                && members.iter().any(|m| m["id"] == other)
                        })
                })
            }),
        "Explicit group merge did not retain exact members",
    )?;
    Ok(())
}

pub(super) fn select(f: &mut Fixture, id: u64, other: u64) -> Result<()> {
    request(f, &format!("[con_id={id}] focus"), None)?;
    group(f, "mode one_at_a_time")?;
    wait_true(
        "group one-at-a-time remains an independent projection mask",
        || Ok(view(f, id)?["visible"] == true && view(f, other)?["visible"] == false),
    )?;
    let first_mask = f.tree()?;
    request(f, &format!("[con_id={other}] focus"), None)?;
    wait_true(
        "native focus selects projected group backing on current Space",
        || {
            Ok(view(f, id)?["visible"] == false
                && view(f, other)?["visible"] == true
                && current_workspace(f)?["name"] == "2")
        },
    )?;
    save(
        &f.options.output.join("group-mask.json"),
        &json!({"before":first_mask,"after":f.tree()?}),
    )?;
    Ok(())
}

pub(super) fn together(f: &mut Fixture, id: u64, other: u64) -> Result<()> {
    group(f, "mode all_together")?;
    wait_true("together group presents both projected members", || {
        Ok(view(f, id)?["visible"] == true && view(f, other)?["visible"] == true)
    })?;
    group(f, "off")?;
    Ok(())
}
