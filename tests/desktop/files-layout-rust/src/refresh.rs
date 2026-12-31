use super::*;

pub(super) fn reload(fixture: &Fixture, before: &Value) -> Result<()> {
    fixture.key(&["-k", "F5"])?;
    history_wait(fixture, "refresh", |v| v["ready"] == true)?;
    thread::sleep(Duration::from_millis(250));
    require(
        fixture.state()?["selection"] == before["selection"],
        "Refresh changed selection",
    )?;
    Ok(())
}

pub(super) fn failed_path(fixture: &Fixture, first: &str) -> Result<()> {
    let committed = fixture.state()?;
    history_navigate(fixture, &format!("{first}/not-a-directory"))?;
    history_wait(fixture, "failed navigation", |v| {
        v["ready"] == true && v["error"].as_str().is_some_and(|s| !s.is_empty())
    })?;
    thread::sleep(Duration::from_millis(250));
    let failed = fixture.state()?;
    require(
        failed["path"] == committed["path"]
            && failed["historyIndex"] == committed["historyIndex"]
            && failed["selection"] == committed["selection"],
        "Failed navigation changed committed entry",
    )?;
    Ok(())
}

pub(super) fn sort(fixture: &Fixture, checks: &mut Vec<String>, mode: &str) -> Result<()> {
    if mode == "list" {
        let previous = fixture.state()?["selection"].clone();
        for _ in 0..2 {
            fixture.ipc("sort", &[])?;
            history_wait(fixture, "sort", |v| v["ready"] == true)?;
            thread::sleep(Duration::from_millis(300));
            require(
                fixture.state()?["selection"] == previous,
                "Sort changed captured object selection",
            )?;
        }
        checks.push("Changed sort coordinates reconcile captured object identity without selecting a replacement index"
                .to_owned());
    }
    Ok(())
}
