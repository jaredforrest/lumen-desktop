use super::*;

pub(super) fn creation(
    fixture: &mut Fixture<'_>,
    x: &Path,
    aa: i64,
    bb: i64,
    original_ws: &BTreeMap<i64, String>,
) -> Result<()> {
    let parent = pair::create(fixture, aa, bb, original_ws)?;
    pair::initial_ratio(fixture, aa)?;
    pair::snapshot(fixture, aa, bb)?;
    let parent_id = pair::hide(fixture, aa, bb, &parent)?;
    pair::restore(fixture, aa, parent_id)?;
    pair::minimize(fixture, x, aa, bb, parent_id)?;
    pair::unrelated(fixture, aa)?;
    Ok(())
}

pub(super) fn divider(
    options: &Options,
    fixture: &mut Fixture<'_>,
    aa: i64,
    cc: i64,
) -> Result<(f64, f64, f64)> {
    divider::drag(options, fixture, aa, cc)?;
    divider::double_click(fixture, aa)?;
    let (elapsed, after_repress) = divider::rapid(fixture, aa)?;
    let after_second_drag = divider::repress(fixture, aa, after_repress)?;
    Ok((elapsed, after_repress, after_second_drag))
}

pub(super) fn placement(
    fixture: &mut Fixture<'_>,
    [aa, bb, cc]: [i64; 3],
    original: &BTreeMap<i64, Value>,
    original_ws: &BTreeMap<i64, String>,
) -> Result<()> {
    placement::leave(fixture, [aa, bb, cc], original, original_ws)?;
    placement::restore(fixture, aa, cc, original, original_ws)?;
    placement::replace(fixture, cc, original, original_ws)?;
    placement::close(fixture, aa, bb, original)?;
    placement::fullscreen(fixture, aa, cc, original)?;
    placement::hide(fixture, aa, cc, original)?;
    placement::unhide(fixture, aa, cc, original, original_ws)?;
    Ok(())
}

pub(super) fn bounds(fixture: &mut Fixture<'_>, aa: i64) -> Result<()> {
    bounds::fixed(fixture, aa)?;
    let (bounded, bound, bound_ws) = bounds::bounded(fixture, aa)?;
    bounds::divider(fixture, aa, bounded, bound, &bound_ws)?;
    Ok(())
}

pub(super) fn transient(fixture: &mut Fixture<'_>, aa: i64, cc: i64) -> Result<()> {
    let (parent_client, parent_id, dialog_id, before_a) = transient::launch(fixture, aa)?;
    transient::reject(
        fixture,
        aa,
        &before_a,
        (parent_client, parent_id),
        dialog_id,
    )?;
    let dialog_id = transient::paired(fixture, aa, parent_id, parent_client)?;
    transient::follow(fixture, aa, parent_id, dialog_id)?;
    transient::replace(fixture, aa, cc, parent_id, dialog_id)?;
    transient::move_workspace(fixture, aa, cc, parent_id, dialog_id)?;
    detach::clear(fixture, aa, parent_id, parent_client, dialog_id)?;
    let dialog_id = detach::restore(fixture, aa, parent_id, parent_client)?;
    detach::close(fixture, aa, parent_client, dialog_id)?;
    Ok(())
}

pub(super) fn survivors(fixture: &mut Fixture<'_>, aa: i64) -> Result<()> {
    let (survivor_parent, parent_id, parent_ws, dialog_id) = detach::survivor(fixture, aa)?;
    detach::unpair(fixture, parent_id, dialog_id, survivor_parent, &parent_ws)?;
    detach::reveal(fixture, aa)?;
    Ok(())
}

pub(super) fn output_loss(fixture: &mut Fixture<'_>, x: &Path, aa: i64, cc: i64) -> Result<()> {
    output::remove(fixture, aa, cc)?;
    output::leave(fixture, aa, cc)?;
    output::verify(fixture, aa, cc)?;
    output::capability(fixture)?;
    let (ordinary, ordinary_before, ordinary_box, ordinary_workspace) = output::ordinary(fixture)?;
    let (ordinary_minimized, ordinary_restored) = output::minimize(
        fixture,
        ordinary,
        &ordinary_before,
        &ordinary_box,
        &ordinary_workspace,
    )?;
    output::save(
        x,
        ordinary,
        &ordinary_before,
        &ordinary_minimized,
        &ordinary_restored,
    )?;
    output::check_log(x)?;
    Ok(())
}
