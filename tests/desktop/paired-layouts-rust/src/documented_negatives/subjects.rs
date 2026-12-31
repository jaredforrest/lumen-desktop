use super::*;

pub(super) fn launch(fixture: &mut Fixture<'_>) -> Result<(usize, u32, i64, i64, i64)> {
    let client = fixture.children.launch(
        Path::new(env!("LUMEN_PAIR_RELATIONSHIP_CLIENT")),
        &[],
        &fixture.values,
        &fixture
            .options
            .output
            .join("paired-relationships-client.log"),
        true,
    )?;
    let pid = fixture.children.0[client].id();
    let old_owner = id(&wait("relationship old owner", || {
        relationship_window(fixture, "Relationship 0", pid)
    })?)?;
    let new_owner = id(&wait("relationship new owner", || {
        relationship_window(fixture, "Relationship 1", pid)
    })?)?;
    let initial_dialog = id(&wait("relationship initial dialog", || {
        relationship_window(fixture, "Relationship 2", pid)
    })?)?;
    require(
        fixture.required(initial_dialog)?["lumen_relationships"]["parent"] == old_owner,
        "Initial actual protocol owner missing",
    )?;
    fixture.client(client, "close-panel")?;
    wait("close initial relationship dialog", || {
        Ok(fixture.find(initial_dialog)?.is_none().then_some(()))
    })?;
    Ok((client, pid, old_owner, new_owner, initial_dialog))
}

pub(super) fn open(
    fixture: &mut Fixture<'_>,
    anchor: i64,
    client: usize,
    pid: u32,
    old_owner: i64,
    new_owner: i64,
    initial_dialog: i64,
) -> Result<(String, i64, Value)> {
    fixture.yes(&format!("lumen_pair create {anchor} {old_owner}"))?;
    let pair_workspace = fixture.workspace(anchor)?;
    fixture.client(client, "reopen-panel")?;
    let dialog = id(&wait("fresh tracked paired dialog", || {
        let Some(node) = relationship_window(fixture, "Relationship 2", pid)? else {
            return Ok(None);
        };
        let cid = id(&node)?;
        Ok((cid != initial_dialog
            && node["lumen_relationships"]["parent"] == old_owner
            && fixture.workspace(cid)? == pair_workspace)
            .then_some(node))
    })?)?;
    let original = relationship_subjects(fixture, old_owner, new_owner, dialog)?;
    Ok((pair_workspace, dialog, original))
}

pub(super) fn reparent(
    fixture: &mut Fixture<'_>,
    client: usize,
    old_owner: i64,
    new_owner: i64,
    pair_workspace: &str,
    dialog: i64,
) -> Result<Value> {
    fixture.client(client, "reparent")?;
    wait(
        "actual owner changes from paired old owner to new owner",
        || {
            let node = fixture.required(dialog)?;
            Ok((node["lumen_relationships"]["parent"] == new_owner
                && fixture.workspace(dialog)? == fixture.workspace(new_owner)?
                && fixture.workspace(dialog)? != *pair_workspace)
                .then_some(()))
        },
    )?;
    let reparented = relationship_subjects(fixture, old_owner, new_owner, dialog)?;
    Ok(reparented)
}

pub(super) fn verify(
    fixture: &mut Fixture<'_>,
    anchor: i64,
    old_owner: i64,
    new_owner: i64,
    dialog: i64,
    original: &Value,
    reparented: &Value,
) -> Result<()> {
    fixture.yes(&format!(
        "[con_id={old_owner}] move container to workspace paired-old-owner"
    ))?;
    require(
        fixture.workspace(dialog)? == fixture.workspace(new_owner)?
            && fixture.workspace(dialog)? != fixture.workspace(old_owner)?,
        "Dialog still followed retired protocol owner",
    )?;
    fixture.yes(&format!(
        "[con_id={new_owner}] move container to workspace paired-new-owner"
    ))?;
    wait("reparented dialog follows actual new owner", || {
        Ok((fixture.workspace(dialog)? == "paired-new-owner").then_some(()))
    })?;
    save(
        fixture,
        "actual-owner-reparent.json",
        &json!({"oldOwner":old_owner,"newOwner":new_owner,"dialog":dialog,"before":original,"reparented":reparented,
                "afterOldAndNewMoves":relationship_subjects(fixture,old_owner,new_owner,dialog)?}),
    )?;
    fixture.yes(&format!("lumen_pair leave {anchor}"))?;
    Ok(())
}
