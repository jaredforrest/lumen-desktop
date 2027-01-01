use super::*;

pub(super) fn launch(fixture: &mut Fixture<'_>, aa: i64) -> Result<(usize, i64, i64, Value)> {
    // A protocol-owned transient stays visible and never becomes a primary pane.
    let parent_client = fixture.launch_client("free", "transient-parent.log")?;
    let parent_id = id(&fixture
        .app("constraint-test")?
        .ok_or("Transient parent missing")?)?;
    fixture.client(parent_client, "f")?;
    let dialog = wait("protocol transient", || fixture.app("constraint-dialog"))?;
    let dialog_id = id(&dialog)?;
    let before_a = fixture.box_rect(aa)?;
    require(
        dialog["lumen_pair"]["eligible"] == false,
        "Protocol dialog was eligible for pairing",
    )?;
    Ok((parent_client, parent_id, dialog_id, before_a))
}

pub(super) fn reject(
    fixture: &mut Fixture<'_>,
    aa: i64,
    before_a: &Value,
    (parent_client, parent_id): (usize, i64),
    dialog_id: i64,
) -> Result<()> {
    fixture.no(&format!("lumen_pair create {aa} {dialog_id}"))?;
    require(
        fixture.box_rect(aa)? == *before_a,
        "Dialog rejection moved source",
    )?;
    fixture.no(&format!("lumen_pair create {aa} {parent_id}"))?;
    require(
        fixture.box_rect(aa)? == *before_a,
        "Parent with open dialog moved source",
    )?;
    fixture.client(parent_client, "d")?;
    wait("first dialog closure", || {
        Ok(fixture.app("constraint-dialog")?.is_none().then_some(()))
    })?;
    Ok(())
}

pub(super) fn paired(
    fixture: &mut Fixture<'_>,
    aa: i64,
    parent_id: i64,
    parent_client: usize,
) -> Result<i64> {
    fixture.yes(&format!("lumen_pair create {aa} {parent_id}"))?;
    let pair_space = fixture.workspace(aa)?;
    fixture.client(parent_client, "f")?;
    let dialog = wait("paired protocol transient", || {
        fixture.app("constraint-dialog")
    })?;
    let dialog_id = id(&dialog)?;
    require(
        fixture.workspace(dialog_id)? == pair_space
            && dialog["visible"] == true
            && dialog["focused"] == true,
        "Paired transient was not visible and focused",
    )?;
    require(
        fixture.required_parent(aa)?["nodes"]
            .as_array()
            .is_some_and(|nodes| nodes.len() == 2),
        "Transient became a third pair member",
    )?;
    fixture.screenshot("transient-dialog.png", None)?;
    Ok(dialog_id)
}

pub(super) fn follow(
    fixture: &mut Fixture<'_>,
    aa: i64,
    parent_id: i64,
    dialog_id: i64,
) -> Result<()> {
    fixture.yes(&format!("lumen_pair leave {parent_id}"))?;
    require(
        fixture.workspace(dialog_id)? == fixture.workspace(parent_id)?
            && fixture.required(dialog_id)?["visible"] == true,
        "Transient did not follow owner leave",
    )?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    fixture.yes(&format!("lumen_pair create {aa} {parent_id}"))?;
    require(
        fixture.workspace(dialog_id)? == fixture.workspace(parent_id)?,
        "Transient did not follow paired owner",
    )?;
    Ok(())
}

pub(super) fn replace(
    fixture: &mut Fixture<'_>,
    aa: i64,
    cc: i64,
    parent_id: i64,
    dialog_id: i64,
) -> Result<()> {
    fixture.yes(&format!("lumen_pair replace {aa} {cc}"))?;
    require(
        fixture.workspace(dialog_id)? == fixture.workspace(parent_id)?
            && fixture.workspace(dialog_id)? != fixture.workspace(aa)?,
        "Transient did not follow outgoing partner",
    )?;
    Ok(())
}

pub(super) fn move_workspace(
    fixture: &mut Fixture<'_>,
    aa: i64,
    cc: i64,
    parent_id: i64,
    dialog_id: i64,
) -> Result<()> {
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    fixture.yes(&format!("lumen_pair leave {cc}"))?;
    fixture.yes(&format!("lumen_pair create {aa} {parent_id}"))?;
    fixture.yes(&format!(
        "[con_id={parent_id}] move container to workspace 7"
    ))?;
    require(
        fixture.workspace(dialog_id)? == "7" && fixture.workspace(parent_id)? == "7",
        "Transient did not follow external owner move",
    )?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    Ok(())
}
