use super::*;

pub(super) fn prepare(fixture: &mut Fixture<'_>, client: usize, dialog: i64) -> Result<()> {
    fixture.client(client, "unparent")?;
    wait("modal subject independent", || {
        let node = fixture.required(dialog)?;
        Ok((node["lumen_relationships"]["parent"].is_null()
            && node["lumen_pair"]["eligible"] == true)
            .then_some(()))
    })?;
    fixture.client(client, "modal")?;
    wait("actual parentless modal subject excluded", || {
        let node = fixture.required(dialog)?;
        Ok((node["lumen_relationships"]["modal"] == true
            && node["lumen_relationships"]["parent"].is_null()
            && node["lumen_pair"]["eligible"] == false)
            .then_some(()))
    })?;
    Ok(())
}

pub(super) fn check(
    fixture: &mut Fixture<'_>,
    anchor: i64,
    dialog: i64,
) -> Result<(Value, Value, Value)> {
    let before = json!({"anchor":fixture.required(anchor)?,"modal":fixture.required(dialog)?});
    require(
        before["anchor"]["lumen_pair"]["eligible"] == true,
        "Modal rejection source is not independently eligible",
    )?;
    let command = fixture.rejected(
        &format!("lumen_pair create {anchor} {dialog}"),
        "modal-primary-command.json",
        PAIR_ERROR,
    )?;
    let after = json!({"anchor":fixture.required(anchor)?,"modal":fixture.required(dialog)?});
    require(
        before == after,
        "Modal primary rejection changed native state",
    )?;
    Ok((before, command, after))
}

pub(super) fn clear(
    fixture: &mut Fixture<'_>,
    anchor: i64,
    client: usize,
    dialog: i64,
    before: &Value,
    command: &Value,
    after: &Value,
) -> Result<()> {
    fixture.client(client, "unmodal")?;
    wait(
        "same subject becomes eligible after protocol modal removal",
        || {
            let node = fixture.required(dialog)?;
            Ok((node["lumen_relationships"]["modal"] == false
                && node["lumen_pair"]["eligible"] == true)
                .then_some(()))
        },
    )?;
    fixture.yes(&format!("lumen_pair create {anchor} {dialog}"))?;
    require(
        fixture.required(anchor)?["lumen_pair"]["partner"] == dialog,
        "Unmodal same-window positive did not pair exact subject",
    )?;
    save(
        fixture,
        "modal-primary-rejection.json",
        &json!({"before":before,"after":after,"command":command,"unmodalPositive":fixture.required(dialog)?}),
    )?;
    Ok(())
}

pub(super) fn finish(
    fixture: &mut Fixture<'_>,
    anchor: i64,
    client: usize,
    pid: u32,
    dialog: i64,
) -> Result<()> {
    fixture.yes(&format!("lumen_pair leave {dialog}"))?;
    fixture.yes(&format!("lumen_pair leave {anchor}"))?;
    fixture.client(client, "quit")?;
    fixture.children.wait_exit(client)?;
    wait("relationship client windows reaped", || {
        Ok(relationship_window(fixture, "Relationship 0", pid)?
            .is_none()
            .then_some(()))
    })?;
    Ok(())
}
