use super::*;

pub(super) fn activate(
    fixture: &mut Fixture<'_>,
    kind: &str,
    client: usize,
    command: &str,
    active: &str,
) -> Result<(Value, PathBuf)> {
    let original = fixture.reset()?;
    fixture.at(f(&original, "x")? + 150.0, f(&original, "y")? + 100.0)?;
    fixture.motion(1.0, 1.0)?;
    fixture.children.send(client, command)?;
    let log = fixture
        .options
        .output
        .join(format!("constraint-{kind}.log"));
    wait(active, || {
        Ok(fs::read_to_string(&log)?
            .lines()
            .any(|line| line == active)
            .then_some(()))
    })?;
    Ok((original, log))
}

pub(super) fn drag(fixture: &mut Fixture<'_>, original: &Value, active: &str) -> Result<()> {
    let begin = fixture.event_count();
    fixture.button("p")?;
    fixture.motion(-2000.0, -2000.0)?;
    fixture.collect(350)?;
    fixture.release()?;
    require(
        !fixture.subscriber.events[begin..]
            .iter()
            .any(|event| event["phase"] == "preview" || event["phase"] == "commit"),
        format!("{active} pointer generated edge tiling"),
    )?;
    require(
        fixture.outer_rect()? == *original,
        format!("{active} pointer moved client"),
    )?;
    Ok(())
}

pub(super) fn verify_motion(active: &str, log: &std::path::Path) -> Result<()> {
    let log_text = fs::read_to_string(log)?;
    let reports = log_text
        .lines()
        .filter(|line| line.starts_with("motion "))
        .map(|line| {
            let values = line.split_whitespace().skip(1).collect::<Vec<_>>();
            if values.len() != 2 {
                return Err(fail("Malformed pointer motion record"));
            }
            Ok((values[0].parse::<f64>()?, values[1].parse::<f64>()?))
        })
        .collect::<Result<Vec<_>>>()?;
    require(
        !reports.is_empty()
            && reports
                .iter()
                .all(|(x, y)| (0.0..=400.0).contains(x) && (0.0..=300.0).contains(y)),
        format!("{active} pointer escaped client: {reports:?}"),
    )?;
    Ok(())
}

pub(super) fn released(fixture: &mut Fixture<'_>) -> Result<()> {
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(0.0, 360.0)?;
    fixture.collect(320)?;
    fixture.release()?;
    require(
        fixture.phase(begin, "commit"),
        "Released pointer constraint blocked valid drag",
    )?;
    Ok(())
}
