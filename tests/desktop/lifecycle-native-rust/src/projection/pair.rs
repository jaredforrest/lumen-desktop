use super::*;

pub(super) fn launch_source(f: &mut Fixture, program: &std::path::Path) -> Result<Vec<Value>> {
    let paired_source_folder = f.options.output.join("paired-source");
    fs::create_dir(&paired_source_folder)?;
    request(f, "workspace 2", None)?;
    let paired_process = f.launch(
        program,
        &[
            paired_source_folder.to_str().ok_or("Paired source path")?,
            "org.example.MruB",
        ],
        "paired-source.log",
    )?;
    let paired_pid = f.processes[paired_process].0.id();
    let paired_views = wait("independent paired source documents", || {
        let views = nodes(f)?
            .into_iter()
            .filter(|n| n["pid"] == paired_pid)
            .collect::<Vec<_>>();
        Ok((views.len() == 2).then_some(views))
    })?;
    Ok(paired_views)
}

pub(super) fn identify(f: &mut Fixture, paired_views: &[Value]) -> Result<u64> {
    let paired_source = paired_views
        .iter()
        .find(|n| n["name"] == "Lifecycle document 1")
        .and_then(|n| n["id"].as_u64())
        .ok_or("Exact paired source document")?;
    let extra = paired_views
        .iter()
        .find(|n| n["id"] != paired_source)
        .and_then(|n| n["id"].as_u64())
        .ok_or("Extra paired source document")?;
    request(f, &format!("[con_id={extra}] kill"), None)?;
    wait_true("paired source exact QObject identity ready", || {
        let foreign = view(f, paired_source)?["foreign_toplevel_identifier"].clone();
        Ok(!nodes(f)?.iter().any(|n| n["id"] == extra)
            && audit(f)?["windows"]
                .as_array()
                .is_some_and(|windows| windows.iter().any(|w| w["foreignId"] == foreign)))
    })?;
    Ok(paired_source)
}

pub(super) fn create(f: &mut Fixture, id: u64, ordinary: u64) -> Result<(Value, Value)> {
    request(f, &format!("lumen_pair create {id} {ordinary}"), None)?;
    let paired_before = view(f, id)?;
    let partner_before = view(f, ordinary)?;
    require(
        paired_before["lumen_all_desktops"]["enabled"] == true
            && paired_before["lumen_all_desktops"]["supported"] == false
            && paired_before["lumen_all_desktops"]["reason"] == "paired-layout-unsupported",
        "Assigned pair did not retain explicit intent with suspended projection",
    )?;
    Ok((paired_before, partner_before))
}

pub(super) fn switch(
    f: &mut Fixture,
    id: u64,
    ordinary: u64,
    paired_source: u64,
    paired_before: &Value,
    partner_before: &Value,
) -> Result<()> {
    switch_to(
        f,
        paired_source,
        "org.example.MruB",
        "global-away-from-assigned-pair",
        false,
    )?;
    switch_to(f, id, APP, "global-back-to-assigned-pair", false)?;
    save(
        &f.options.output.join("paired-global-activation.json"),
        &json!({"before":paired_before,"partnerBefore":partner_before,"after":view(f,id)?,
                "partnerAfter":view(f,ordinary)?,"tree":f.tree()?}),
    )?;
    Ok(())
}

pub(super) fn leave(
    f: &mut Fixture,
    id: u64,
    ordinary: u64,
    paired_before: &Value,
    partner_before: &Value,
) -> Result<()> {
    require(
        view(f, id)?["lumen_pair"] == paired_before["lumen_pair"]
            && view(f, ordinary)?["lumen_pair"] == partner_before["lumen_pair"]
            && view(f, id)?["lumen_all_desktops"]["enabled"] == true
            && current_workspace(f)?["name"]
                == paired_before["lumen_all_desktops"]["origin_workspace"]["name"],
        "Global activation mutated assigned pair or failed origin focus",
    )?;
    request(f, &format!("lumen_pair leave {id}"), None)?;
    request(f, "workspace 2", None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    Ok(())
}
