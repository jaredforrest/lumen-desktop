use super::*;

pub(super) fn slots(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    id: &Value,
    initial: &Value,
) -> Result<()> {
    slots::hidden_window(ctx, id)?;

    checks.push("An actual unrelated minimized native window does not block an absent destination; its \
        complete frame, placement and hidden state remain unchanged by the independent transfer");
    slots::locked(ctx, id)?;

    checks.push("Native lock refuses captured transfer without frame or state mutation; owned lock process is reaped");
    slots::tiled(ctx, id)?;

    let empty = slots::create(ctx)?;

    slots::drop(ctx, id, &empty)?;

    checks.push("Actual logical persistent empty desktop is created and receives a physical production drop \
        in one callback, with Overview focus retained");
    slots::explicit(ctx, id, initial)?;

    checks.push("Existing explicit Overview Move command continues to move the exact live source to its \
        selected logical desktop");
    Ok(())
}

pub(super) fn files(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    destination: &Value,
) -> Result<Value> {
    let files = files::show(ctx)?;

    let original_source = files::open(ctx, &files)?;

    let files_before = files::drop(ctx, destination, &files)?;

    files::verify(ctx, &files, &files_before)?;

    checks.push("Actual ordinary production Files window shares the exact native transfer path without an \
        application-name exemption, preserving identity/frame and Overview focus");
    Ok(original_source)
}
