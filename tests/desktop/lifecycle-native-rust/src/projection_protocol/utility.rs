use super::*;

pub(super) fn present_utility(
    f: &mut Fixture,
    client: usize,
    id: u64,
    log: &std::path::Path,
    background_id: u64,
) -> Result<u64> {
    send(f, client, log, "unmodal", "global-modal-close")?;
    wait_true("global modal child retired", || {
        Ok(!nodes(f)?.iter().any(|n| n["id"] == background_id))
    })?;
    request(f, "workspace 3", None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    send(f, client, log, "owned-utility", "explicit-other-app-child")?;
    let utility = wait("real other-application owned child", || {
        Ok(nodes(f)?
            .into_iter()
            .find(|n| n["app_id"] == "org.example.ProjectionUtility"))
    })?;
    let utility_id = utility["id"].as_u64().ok_or("Utility identity")?;
    Ok(utility_id)
}

pub(super) fn parent_assignment(f: &mut Fixture, id: u64, utility_id: u64) -> Result<()> {
    f.call(
        "lumen-spaces",
        &["assign", "wayland:org.example.ProjectionProtocol", "all"],
    )?;
    let unassigned = view(f, utility_id)?;
    save(
        &f.options.output.join("other-app-no-inheritance.json"),
        &json!({"owner":view(f,id)?,"utility":unassigned,"tree":f.tree()?}),
    )?;
    require(
        unassigned["lumen_all_desktops"]["enabled"] == false
            && unassigned["lumen_all_desktops"]["reason"] == "owned-family-pending",
        "Parent application assignment must not inherit authority over utility child",
    )?;
    Ok(())
}

pub(super) fn assign_utility(f: &mut Fixture, id: u64, utility_id: u64) -> Result<()> {
    f.call(
        "lumen-spaces",
        &["assign", "wayland:org.example.ProjectionUtility", "all"],
    )?;
    wait_true(
        "explicit utility application assignment converges direct flag",
        || {
            Ok(
                view(f, utility_id)?["lumen_all_desktops"]["enabled"] == true
                    && view(f, id)?["lumen_all_desktops"]["supported"] == true,
            )
        },
    )?;
    Ok(())
}

pub(super) fn unparent(
    f: &mut Fixture,
    id: u64,
    utility_id: u64,
    client: usize,
    log: &std::path::Path,
) -> Result<()> {
    request(f, "workspace 3", None)?;
    request(f, &format!("[con_id={utility_id}] focus"), None)?;
    let before_unparent = f.tree()?;
    send(f, client, log, "unparent", "direct-utility-unparent")?;
    let after_unparent = f.tree()?;
    save(
        &f.options.output.join("explicit-utility-unparent.json"),
        &json!({"before":before_unparent,"after":after_unparent,"owner":view(f,id)?,"utility":view(f,utility_id)?}),
    )?;
    require(
        view(f, utility_id)?["lumen_all_desktops"]["enabled"] == true
            && view(f, utility_id)?["lumen_all_desktops"]["supported"] == true,
        "Unparent discarded explicit utility direct intent",
    )?;
    Ok(())
}

pub(super) fn independent(f: &mut Fixture, id: u64, utility_id: u64) -> Result<()> {
    f.call(
        "lumen-spaces",
        &["assign", "wayland:org.example.ProjectionProtocol", "none"],
    )?;
    request(f, &operation(&view(f, id)?, false)?, None)?;
    save(
        &f.options.output.join("independent-parent-clear.json"),
        &json!({"owner":view(f,id)?,"utility":view(f,utility_id)?,"current":current_workspace(f)?,"focus":focused(f)?,
                "tree":f.tree()?}),
    )?;
    require(
        view(f, utility_id)?["lumen_all_desktops"]["enabled"] == true
            && view(f, utility_id)?["visible"] == true
            && focused(f)? == utility_id
            && current_workspace(f)?["name"] == "3",
        "Clearing former owner changed independent utility intent or stole focus",
    )?;
    Ok(())
}
