use super::*;

pub(super) fn preview(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<()> {
    fixture.open_batch()?;
    fixture.field("batch-rename-first", "lower", children, pointer)?;
    fixture.field("batch-rename-second", "LOWER", children, pointer)?;
    let before = names(&fixture.docs)?;
    fixture.preview(children, pointer)?;
    require(
        fixture.state()?["canConfirm"] == true && names(&fixture.docs)? == before,
        "Preview changed files or disabled confirmation",
    )?;
    call(
        "grim",
        &[fixture
            .out
            .join("preview.png")
            .to_str()
            .ok_or("Preview path invalid")?],
        &fixture.envs,
    )?;
    checks.push("Actual Ctrl+A/F2 opens captured sibling preview and writes no files");
    Ok(())
}

pub(super) fn confirm(fixture: &Fixture, checks: &mut Vec<&'static str>) -> Result<f64> {
    let started = Instant::now();
    fixture.key(&["-k", "Tab", "-k", "Return"])?;
    wait("rename confirmation", || {
        Ok((fixture.state()?["reply"]["action"] == "rename-confirm").then_some(()))
    })?;
    let latency = started.elapsed().as_secs_f64();
    require(latency <= 5.0, "Confirmation exceeded five seconds")?;
    require(
        fs::read_to_string(fixture.docs.join("LOWER-one.txt"))? == "one"
            && fs::read_to_string(fixture.docs.join("LOWER-two.txt"))? == "two",
        "Case-only rename failed",
    )?;
    require(
        fixture.state()?["reply"]["rows"]
            .as_array()
            .is_some_and(|rows| rows.iter().all(|row| row["status"] == "renamed")),
        "Per-item rename results missing",
    )?;
    checks.push(
        "Actual keyboard confirmation commits case-only changes and exposes per-item results",
    );
    Ok(latency)
}

pub(super) fn escape(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<()> {
    fixture.click("batch-rename-cancel", children, pointer)?;
    wait("dialog closed", || {
        Ok((fixture.state()?["open"] == false).then_some(()))
    })?;
    wait("Files ready", || {
        Ok((fixture.state()?["ready"] == true).then_some(()))
    })?;
    fixture.open_batch()?;
    fixture.field("batch-rename-first", "LOWER", children, pointer)?;
    fixture.field("batch-rename-second", "UPPER", children, pointer)?;
    fixture.preview(children, pointer)?;
    fixture.key(&["-k", "Escape"])?;
    wait("Escape close", || {
        Ok((fixture.state()?["open"] == false).then_some(()))
    })?;
    require(
        !fixture.docs.join("UPPER-one.txt").exists(),
        "Escape committed rename",
    )?;
    checks.push("Escape cancels a prepared preview without any rename");
    Ok(())
}

pub(super) fn replaced(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<()> {
    fixture.open_batch()?;
    fixture.field("batch-rename-first", "LOWER", children, pointer)?;
    fixture.field("batch-rename-second", "UPPER", children, pointer)?;
    fixture.preview(children, pointer)?;
    fs::write(fixture.docs.join("replacement"), "replacement")?;
    fs::rename(
        fixture.docs.join("replacement"),
        fixture.docs.join("LOWER-two.txt"),
    )?;
    fixture.click("batch-rename-confirm", children, pointer)?;
    wait("replaced source rejection", || {
        Ok((fixture.state()?["reply"]["action"] == "rename-confirm").then_some(()))
    })?;
    require(
        fixture.state()?["reply"]["error"]
            .as_str()
            .is_some_and(|error| !error.is_empty())
            && !fixture.docs.join("UPPER-one.txt").exists()
            && fs::read_to_string(fixture.docs.join("LOWER-two.txt"))? == "replacement",
        "Source replacement did not reject confirmation",
    )?;
    checks.push("Source replacement after actual preview rejects the entire confirmation");
    Ok(())
}

pub(super) fn close_rejection(
    fixture: &Fixture,
    children: &mut Children,
    pointer: usize,
) -> Result<()> {
    fixture.click("batch-rename-cancel", children, pointer)?;
    wait("dialog closed", || {
        Ok((fixture.state()?["open"] == false).then_some(()))
    })?;
    Ok(())
}

pub(super) fn collision(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<()> {
    fixture.open_batch()?;
    fixture.field("batch-rename-first", "LOWER", children, pointer)?;
    fixture.field("batch-rename-second", "UPPER", children, pointer)?;
    fixture.preview(children, pointer)?;
    fs::write(fixture.docs.join("UPPER-two.txt"), "bystander")?;
    fixture.click("batch-rename-confirm", children, pointer)?;
    wait("destination collision rejection", || {
        Ok((fixture.state()?["reply"]["action"] == "rename-confirm").then_some(()))
    })?;
    require(
        fixture.state()?["reply"]["error"]
            .as_str()
            .is_some_and(|error| !error.is_empty())
            && !fixture.docs.join("UPPER-one.txt").exists()
            && fs::read_to_string(fixture.docs.join("UPPER-two.txt"))? == "bystander",
        "Destination collision partially renamed files",
    )?;
    checks.push("Destination created after actual preview cannot be replaced or partially rename earlier rows");
    Ok(())
}
