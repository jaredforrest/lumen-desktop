use super::*;

pub(super) fn leave(
    fixture: &mut Fixture<'_>,
    aa: i64,
    bb: i64,
    cc: i64,
    original: &BTreeMap<i64, Value>,
    original_ws: &BTreeMap<i64, String>,
) -> Result<()> {
    fixture.screenshot("paired.png", Some("HEADLESS-1"))?;
    fixture.yes("lumen_window show-desktop-on")?;
    fixture.yes(&format!("lumen_pair swap {aa}"))?;
    require(
        fixture.required(aa)?["lumen_pair"]["side"] == "right"
            && fixture.required(bb)?["lumen_pair"]["side"] == "left",
        "Swap changed wrong pair sides",
    )?;
    fixture.yes("lumen_window show-desktop-on")?;
    fixture.yes(&format!("lumen_pair replace {aa} {cc}"))?;
    require(
        fixture.required(aa)?["lumen_pair"]["partner"].as_i64() == Some(cc),
        "Replacement selected wrong partner",
    )?;
    require(
        fixture.box_rect(bb)? == original[&bb] && fixture.workspace(bb)? == original_ws[&bb],
        "Replaced partner was not restored",
    )?;
    Ok(())
}

pub(super) fn restore(
    fixture: &mut Fixture<'_>,
    aa: i64,
    cc: i64,
    original: &BTreeMap<i64, Value>,
    original_ws: &BTreeMap<i64, String>,
) -> Result<()> {
    fixture.yes("lumen_window show-desktop-on")?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    require(
        fixture.box_rect(aa)? == original[&aa] && fixture.workspace(aa)? == original_ws[&aa],
        "Source leave did not restore geometry",
    )?;
    require(
        fixture.required(cc)?["fullscreen_mode"] == 1
            && fixture.required(cc)?["lumen_pair"]["survivor"] == true
            && fixture.workspace(cc)?.starts_with("paired-"),
        "Partner did not survive source leave",
    )?;
    Ok(())
}

pub(super) fn replace(
    fixture: &mut Fixture<'_>,
    cc: i64,
    original: &BTreeMap<i64, Value>,
    original_ws: &BTreeMap<i64, String>,
) -> Result<()> {
    fixture.yes(&format!(
        "workspace {}",
        serde_json::to_string(&fixture.workspace(cc)?)?
    ))?;
    fixture.yes("lumen_window show-desktop-on")?;
    fixture.yes("lumen_window show-desktop-off")?;
    require(
        fixture.required(cc)?["lumen_pair"]["survivor"] == true
            && fixture.required(cc)?["fullscreen_mode"] == 1,
        "Survivor reveal changed identity",
    )?;
    documented_negatives::survivor(fixture, cc)?;
    fixture.yes("lumen_window show-desktop-on")?;
    fixture.yes(&format!("lumen_pair leave {cc}"))?;
    require(
        fixture.box_rect(cc)? == original[&cc] && fixture.workspace(cc)? == original_ws[&cc],
        "Survivor leave did not restore geometry",
    )?;
    Ok(())
}

pub(super) fn close(
    fixture: &mut Fixture<'_>,
    aa: i64,
    bb: i64,
    original: &BTreeMap<i64, Value>,
) -> Result<()> {
    // Closing a partner during a divider operation leaves an explicit survivor.
    fixture.yes(&format!("lumen_pair create {aa} {bb}"))?;
    fixture.begin_divider(aa)?;
    fixture.motion(30.0, 0.0)?;
    fixture.yes(&format!("[con_id={bb}] kill"))?;
    wait("closed divider partner", || {
        Ok(fixture.find(bb)?.is_none().then_some(()))
    })?;
    fixture.button("r")?;
    require(
        fixture.required(aa)?["fullscreen_mode"] == 1
            && fixture.required(aa)?["lumen_pair"]["survivor"] == true,
        "Closed partner left a dangling pair",
    )?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    require(
        fixture.box_rect(aa)? == original[&aa],
        "Source did not restore after partner close",
    )?;
    Ok(())
}

pub(super) fn fullscreen(
    fixture: &mut Fixture<'_>,
    aa: i64,
    cc: i64,
    original: &BTreeMap<i64, Value>,
) -> Result<()> {
    fixture.yes(&format!("lumen_pair create {aa} {cc}"))?;
    fixture.yes(&format!("[con_id={cc}] move container to workspace 3"))?;
    require(
        fixture.workspace(cc)? == "3" && fixture.required(aa)?["fullscreen_mode"] == 1,
        "External partner removal changed wrong window",
    )?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    fixture.yes(&format!("[con_id={aa}] fullscreen enable"))?;
    fixture.yes(&format!("lumen_pair create {aa} {cc}"))?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    require(
        fixture.required(aa)?["fullscreen_mode"] == 0 && fixture.box_rect(aa)? == original[&aa],
        "Originally fullscreen source did not restore ordinary geometry",
    )?;
    Ok(())
}

pub(super) fn hide(
    fixture: &mut Fixture<'_>,
    aa: i64,
    cc: i64,
    original: &BTreeMap<i64, Value>,
) -> Result<()> {
    fixture.yes(&format!("lumen_pair leave {cc}"))?;
    fixture.yes(&format!("lumen_pair create {aa} {cc}"))?;
    fixture.yes(&format!("[con_id={aa}] lumen_window hide"))?;
    require(
        fixture.required(aa)?["lumen_state"]["hidden"] == true
            && fixture.required(cc)?["lumen_pair"]["survivor"] == true,
        "Hiding source stranded pair",
    )?;
    fixture.yes(&format!("[con_id={aa}] lumen_window unhide"))?;
    require(
        fixture.box_rect(aa)? == original[&aa],
        "Unhide lost original source geometry",
    )?;
    Ok(())
}

pub(super) fn unhide(
    fixture: &mut Fixture<'_>,
    aa: i64,
    cc: i64,
    original: &BTreeMap<i64, Value>,
    original_ws: &BTreeMap<i64, String>,
) -> Result<()> {
    fixture.yes(&format!("lumen_pair leave {cc}"))?;
    fixture.yes(&format!("lumen_pair create {aa} {cc}"))?;
    fixture.yes(&format!("[con_id={aa}] floating toggle"))?;
    require(
        fixture.box_rect(aa)? == original[&aa]
            && fixture.workspace(aa)? == original_ws[&aa]
            && fixture.required(cc)?["lumen_pair"]["survivor"] == true,
        "Floating transition lost placement",
    )?;
    fixture.yes(&format!("lumen_pair leave {cc}"))?;
    Ok(())
}
