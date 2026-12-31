use super::*;

pub(super) fn launch(fixture: &mut Fixture<'_>) -> Result<(i64, i64, i64)> {
    for name in ["pair-a", "pair-b", "pair-c"] {
        fixture.launch_foot(name)?;
    }
    let aa = id(&fixture.app("pair-a")?.ok_or("Pair A missing")?)?;
    let bb = id(&fixture.app("pair-b")?.ok_or("Pair B missing")?)?;
    let cc = id(&fixture.app("pair-c")?.ok_or("Pair C missing")?)?;
    Ok((aa, bb, cc))
}

pub(super) fn remember(
    fixture: &mut Fixture<'_>,
    ids: [i64; 3],
    original: &mut BTreeMap<i64, Value>,
    original_ws: &mut BTreeMap<i64, String>,
) -> Result<()> {
    for (index, cid) in ids.iter().copied().enumerate() {
        fixture.yes(
            &format!("[con_id={cid}] floating enable, resize set 360 px 300 px, move absolute position {} px {} px",
                100 + index * 180, 130 + index * 35))?;
        original.insert(cid, fixture.box_rect(cid)?);
        original_ws.insert(cid, fixture.workspace(cid)?);
    }
    Ok(())
}

pub(super) fn create(
    fixture: &mut Fixture<'_>,
    aa: i64,
    bb: i64,
    original_ws: &BTreeMap<i64, String>,
) -> Result<Value> {
    fixture.yes(&format!("lumen_pair create {aa} {bb}"))?;
    let parent = fixture.required_parent(aa)?;
    require(
        id(&fixture.required_parent(bb)?)? == id(&parent)?,
        "Both pair members require the same full-screen parent",
    )?;
    require(
        fixture.workspace(aa)?.starts_with("paired-") && fixture.workspace(aa)? != original_ws[&aa],
        "Pair did not enter dedicated workspace",
    )?;
    require(
        fixture.required(aa)?["lumen_pair"]["partner"].as_i64() == Some(bb)
            && fixture.required(bb)?["lumen_pair"]["side"] == "right",
        "Initial native pair identities differ",
    )?;
    Ok(parent)
}

pub(super) fn initial_ratio(fixture: &mut Fixture<'_>, aa: i64) -> Result<()> {
    require(
        (fixture.ratio(aa)? - 0.5).abs() < 0.01,
        "Initial pair ratio differs",
    )?;
    Ok(())
}

pub(super) fn snapshot(fixture: &mut Fixture<'_>, aa: i64, bb: i64) -> Result<()> {
    let observed = fixture.snapshot()?;
    let rows = observed["windows"]
        .as_array()
        .ok_or("Desktop state windows missing")?;
    require(
        rows.iter()
            .filter(|row| row["id"] == format!("w-{aa}") || row["id"] == format!("w-{bb}"))
            .count()
            == 2,
        "Desktop state omitted pair members",
    )?;
    require(
        rows.iter()
            .filter(|row| row["id"] == format!("w-{aa}") || row["id"] == format!("w-{bb}"))
            .all(|row| row["placement"] == "paired"),
        "Desktop state classified pair incorrectly",
    )?;
    documented_negatives::ratios(fixture, aa, bb)?;
    documented_negatives::no_focus(fixture, aa)?;
    Ok(())
}

pub(super) fn hide(fixture: &mut Fixture<'_>, aa: i64, bb: i64, parent: &Value) -> Result<i64> {
    // Show Desktop hides the pair as one group and either member can restore it.
    let parent_id = id(parent)?;
    fixture.yes("lumen_window show-desktop-on")?;
    require(
        fixture.workspace(aa)? == "__i3_scratch"
            && fixture.workspace(bb)? == "__i3_scratch"
            && fixture.required(aa)?["lumen_pair"]["partner"].as_i64() == Some(bb),
        "Show Desktop split or forgot the pair",
    )?;
    fixture.yes("lumen_window show-desktop-off")?;
    require(
        id(&fixture.required_parent(aa)?)? == parent_id && (fixture.ratio(aa)? - 0.5).abs() < 0.01,
        "Show Desktop restore changed pair identity or ratio",
    )?;
    fixture.yes("lumen_window show-desktop-on")?;
    Ok(parent_id)
}

pub(super) fn restore(fixture: &mut Fixture<'_>, aa: i64, parent_id: i64) -> Result<()> {
    fixture.yes(&format!("[con_id={aa}] scratchpad show"))?;
    require(
        id(&fixture.required_parent(aa)?)? == parent_id
            && fixture.workspace(aa)?.starts_with("paired-"),
        "Member activation did not restore pair",
    )?;
    fixture.yes("lumen_window show-desktop-on")?;
    fixture.yes(&format!("lumen_pair ratio {aa} 0.5"))?;
    require(
        id(&fixture.required_parent(aa)?)? == parent_id && (fixture.ratio(aa)? - 0.5).abs() < 0.01,
        "Hidden pair management changed identity",
    )?;
    Ok(())
}

pub(super) fn minimize(
    fixture: &mut Fixture<'_>,
    x: &Path,
    aa: i64,
    bb: i64,
    parent_id: i64,
) -> Result<()> {
    let before_minimize = json!({"member":fixture.required(aa)?,"partner":fixture.required(bb)?,
            "parent":fixture.required_parent(aa)?});
    let unavailable = fixture.unavailable(&format!("[con_id={aa}] lumen_window minimize"))?;
    let after_minimize = json!({"member":fixture.required(aa)?,"partner":fixture.required(bb)?,
            "parent":fixture.required_parent(aa)?});
    fs::write(
        x.join("paired-minimize-rejection.json"),
        serde_json::to_vec_pretty(
            &json!({"before":before_minimize,"after":after_minimize,"command":unavailable}),
        )?,
    )?;
    require(
        before_minimize == after_minimize
            && id(&fixture.required_parent(aa)?)? == parent_id
            && fixture.required(aa)?["lumen_state"]["minimised"] == false,
        "Paired member was minimized",
    )?;
    Ok(())
}

pub(super) fn unrelated(fixture: &mut Fixture<'_>, aa: i64) -> Result<()> {
    let paired_space = fixture.workspace(aa)?;
    fixture.launch_foot("pair-new")?;
    let new_id = id(&fixture.app("pair-new")?.ok_or("New window missing")?)?;
    require(
        fixture.workspace(new_id)? != paired_space
            && fixture.required_parent(aa)?["nodes"]
                .as_array()
                .is_some_and(|nodes| nodes.len() == 2),
        "New window entered pair",
    )?;
    require(
        fixture.app("pair-new")?.ok_or("New window disappeared")?["focused"] == true,
        "New ordinary app was not focused",
    )?;
    fixture.yes(&format!("[con_id={new_id}] kill"))?;
    fixture.yes(&format!(
        "workspace {}",
        serde_json::to_string(&paired_space)?
    ))?;
    Ok(())
}
