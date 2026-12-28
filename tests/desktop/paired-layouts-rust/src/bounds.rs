use super::*;

pub(super) fn fixed(fixture: &mut Fixture<'_>, aa: i64) -> Result<()> {
    // Invalid IDs and incompatible clients must reject before either placement changes.
    let fixed = fixture.launch_client("fixed", "fixed.log")?;
    let ff = id(&fixture
        .app("constraint-test")?
        .ok_or("Fixed client missing")?)?;
    let before_a = fixture.box_rect(aa)?;
    let before_f = fixture.box_rect(ff)?;
    fixture.no(&format!("lumen_pair create {aa} {ff}"))?;
    require(
        fixture.box_rect(aa)? == before_a && fixture.box_rect(ff)? == before_f,
        "Fixed-size rejection changed placement",
    )?;
    fixture.no(&format!("lumen_pair create {aa} 999999999"))?;
    require(
        fixture.box_rect(aa)? == before_a,
        "Stale ID rejection changed source",
    )?;
    fixture.close_client(fixed)?;
    Ok(())
}

pub(super) fn bounded(fixture: &mut Fixture<'_>, aa: i64) -> Result<(usize, i64, String)> {
    let bounded = fixture.launch_client("bounded", "bounded.log")?;
    let bound = id(&fixture
        .app("constraint-test")?
        .ok_or("Bounded client missing")?)?;
    let bound_ws = fixture.workspace(bound)?;
    fixture.yes(&format!("lumen_pair create {aa} {bound}"))?;
    require(
        i(&fixture.box_rect(bound)?, "width")? <= 504,
        "Bounded partner exceeded width limit",
    )?;
    fixture.yes(&format!("lumen_pair ratio {aa} 0.1"))?;
    require(
        i(&fixture.box_rect(bound)?, "width")? <= 504 && fixture.ratio(aa)? > 0.5,
        "Command ratio bypassed client bounds",
    )?;
    Ok((bounded, bound, bound_ws))
}

pub(super) fn divider(
    fixture: &mut Fixture<'_>,
    aa: i64,
    bounded: usize,
    bound: i64,
    bound_ws: &str,
) -> Result<()> {
    thread::sleep(Duration::from_millis(350));
    fixture.begin_divider(aa)?;
    fixture.motion(-1000.0, 0.0)?;
    fixture.button("r")?;
    require(
        i(&fixture.box_rect(bound)?, "width")? <= 504,
        "Physical divider bypassed client bounds",
    )?;
    fixture.yes(&format!("lumen_pair leave {bound}"))?;
    require(
        fixture.workspace(bound)? == *bound_ws
            && fixture.required(bound)?["lumen_pair"]["id"].is_null()
            && fixture.required(aa)?["fullscreen_mode"] == 1,
        "Bounded partner leave lost restoration",
    )?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    fixture.close_client(bounded)?;
    Ok(())
}
