use super::*;

pub(super) fn raise(
    f: &mut Fixture,
    id: u64,
    folder: &std::path::Path,
    other_folder: &std::path::Path,
    driver: usize,
    ordinary: u64,
) -> Result<(i64, i64)> {
    let mut position = (0, 0);
    click(
        f,
        driver,
        &mut position,
        (180, 220),
        other_folder,
        1,
        ordinary,
        "ordinary-overlap",
    )?;
    click(
        f,
        driver,
        &mut position,
        (40, 80),
        folder,
        1,
        id,
        "projected-exposed",
    )?;
    click(
        f,
        driver,
        &mut position,
        (180, 220),
        folder,
        2,
        id,
        "projected-raised-overlap",
    )?;
    require(
        clicks(other_folder)? == 1,
        "Projection raise leaked overlap click to ordinary window",
    )?;
    Ok(position)
}

pub(super) fn return_focus(
    f: &mut Fixture,
    other_folder: &std::path::Path,
    driver: usize,
    ordinary: u64,
    mut position: (i64, i64),
) -> Result<()> {
    request(f, &format!("[con_id={ordinary}] focus"), None)?;
    click(
        f,
        driver,
        &mut position,
        (180, 220),
        other_folder,
        2,
        ordinary,
        "ordinary-raised-overlap",
    )?;
    f.call(
        "grim",
        &[f.options
            .output
            .join("physical-stacking.png")
            .to_str()
            .ok_or("Screenshot path")?],
    )?;
    Ok(())
}
