use super::*;

#[derive(Clone, Copy)]
pub(super) struct SelectionTarget<'a> {
    pub window: &'a Value,
    pub pointer: usize,
}

pub(super) fn band(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    mode: &str,
) -> Result<()> {
    let box_geometry = band::open(fixture, mode)?;
    band::commit(fixture, children, checks, pointer, (mode, &box_geometry))?;
    band::escape(fixture, children, checks, pointer, (mode, &box_geometry))?;
    band::control(fixture, children, checks, pointer, (mode, &box_geometry))?;
    band::shift(fixture, children, checks, pointer, (mode, &box_geometry))?;
    band::delegate(fixture, children, checks, pointer, (mode, &box_geometry))?;
    band::sort(fixture, children, checks, pointer, (mode, &box_geometry))?;
    Ok(())
}

pub(super) fn range(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    target: SelectionTarget<'_>,
    mode: &str,
) -> Result<()> {
    let SelectionTarget {
        window: files_window,
        pointer,
    } = target;
    range::anchored(fixture, children, checks, pointer, mode)?;
    range::wheel(fixture, children, checks, pointer, mode)?;
    range::focus_loss(fixture, children, pointer)?;
    range::refocus(fixture, checks, files_window, mode)?;
    Ok(())
}

pub(super) fn lock(
    (options, fixture): (&Options, &SelectionFixture),
    children: &mut Children,
    checks: &mut Vec<String>,
    target: SelectionTarget<'_>,
    mode: &str,
) -> Result<()> {
    let SelectionTarget {
        window: files_window,
        pointer,
    } = target;
    let locker = cancellation::lock(options, fixture, children, pointer, mode)?;
    cancellation::unlock(fixture, children, checks, (files_window, mode), locker)?;
    Ok(())
}

pub(super) fn drag(
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    mode: &str,
) -> Result<()> {
    if mode == "list" || mode == "grid" {
        cancellation::file_drag(fixture, children, pointer)?;
        cancellation::cancel_drag(fixture, children, checks, pointer, mode)?;
    }
    Ok(())
}

pub(super) fn exercise(
    options: &Options,
    fixture: &SelectionFixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    target: SelectionTarget<'_>,
) -> Result<()> {
    let pointer = target.pointer;
    let views = if options.views.is_empty() {
        vec![
            "list".to_owned(),
            "grid".to_owned(),
            "gallery".to_owned(),
            "columns".to_owned(),
        ]
    } else {
        options.views.clone()
    };
    if views.iter().any(|mode| mode == "columns") {
        fixture.column_reply_journey(children, pointer, checks)?;
    }
    for mode in &views {
        selection_cases::band(fixture, children, checks, pointer, mode)?;
        selection_cases::range(fixture, children, checks, target, mode)?;
        selection_cases::lock((options, fixture), children, checks, target, mode)?;
        selection_cases::drag(fixture, children, checks, pointer, mode)?;
    }
    Ok(())
}
