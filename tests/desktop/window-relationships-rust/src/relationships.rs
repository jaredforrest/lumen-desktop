use super::*;
pub(super) fn modal(fixture: &mut Fixture) -> Result<()> {
    fixture.focus(0, None)?;
    fixture.command("modal")?;
    wait("modal utility focus", || {
        let row = fixture.row(2)?;
        Ok((row["lumen_relationships"]["modal"] == true && row["focused"] == true).then_some(()))
    })?;
    fixture.focus(0, Some(2))?;
    fixture.focus(1, None)?;
    fixture.focus(3, None)?;
    Ok(())
}
pub(super) fn reparent(fixture: &mut Fixture) -> Result<()> {
    fixture.command("unmodal")?;
    wait("modal utility unset", || {
        Ok((fixture.row(2)?["lumen_relationships"]["modal"] == false).then_some(()))
    })?;
    fixture.focus(0, None)?;
    fixture.command("reparent")?;
    wait("utility reparenting", || {
        Ok(
            (fixture.row(2)?["lumen_relationships"]["parent"] == fixture.row(1)?["id"])
                .then_some(()),
        )
    })?;
    fixture.command("modal")?;
    fixture.focus(0, None)?;
    fixture.focus(1, Some(2))?;
    Ok(())
}
pub(super) fn unparent(fixture: &mut Fixture, panel: i64) -> Result<()> {
    fixture.command("unparent")?;
    wait("utility parent removal", || {
        Ok(fixture.row(2)?["lumen_relationships"]["parent"]
            .is_null()
            .then_some(()))
    })?;
    fixture.focus(0, None)?;
    fixture.focus(1, None)?;
    fixture.focus(2, None)?;
    require(
        context_row(
            &fixture.context("--tree-context-json", &fixture.tree()?)?,
            panel,
        )?["application_hint"]
            == "org.example.Utility",
        "Parentless utility inherited wrong application hint",
    )?;
    Ok(())
}
pub(super) fn pair_rejected(fixture: &mut Fixture, panel: i64, other: i64) -> Result<()> {
    let before_panel = fixture.row(2)?["rect"].clone();
    let before_other = fixture.row(3)?["rect"].clone();
    fixture.no(&format!("lumen_pair create {other} {panel}"))?;
    require(
        fixture.row(2)?["lumen_pair"]["eligible"] == false
            && fixture.row(2)?["rect"] == before_panel
            && fixture.row(3)?["rect"] == before_other,
        "Parentless modal dialog changed pair placement",
    )?;
    Ok(())
}
pub(super) fn destroy_dialog(fixture: &mut Fixture, other: i64, panel: i64) -> Result<()> {
    fixture.command("destroy-dialog")?;
    wait("dialog object removal", || {
        Ok(fixture.row(2)?["lumen_relationships"]["modal"]
            .is_null()
            .then_some(()))
    })?;
    fixture.focus(0, None)?;
    require(
        fixture.row(2)?["lumen_pair"]["eligible"] == true,
        "Former dialog remained ineligible",
    )?;
    fixture.yes(&format!("lumen_pair create {other} {panel}"))?;
    require(
        fixture.row(2)?["lumen_pair"]["partner"].as_i64() == Some(other),
        "Eligible utility paired with wrong partner",
    )?;
    for member in [panel, other] {
        fixture.yes(&format!("lumen_pair leave {member}"))?;
    }
    Ok(())
}
pub(super) fn close_parent(fixture: &mut Fixture) -> Result<()> {
    fixture.command("reparent")?;
    fixture.command("modal")?;
    fixture.focus(1, Some(2))?;
    fixture.command("close-second")?;
    wait("second editor closure", || {
        Ok((!fixture.observed()?.contains_key(&1)).then_some(()))
    })?;
    require(
        fixture.row(2)?["lumen_relationships"]["parent"].is_null(),
        "Closing parent retained stale relationship",
    )?;
    fixture.focus(2, None)?;
    fixture.focus(3, None)?;
    Ok(())
}
pub(super) fn close_panel(fixture: &mut Fixture) -> Result<()> {
    fixture.command("close-panel")?;
    wait("panel closure", || {
        Ok((!fixture.observed()?.contains_key(&2)).then_some(()))
    })?;
    fixture.focus(0, None)?;
    fixture.command("close-parent")?;
    wait("editor parent closure", || {
        Ok((!fixture.observed()?.contains_key(&0)).then_some(()))
    })?;
    fixture.focus(3, None)?;
    Ok(())
}
