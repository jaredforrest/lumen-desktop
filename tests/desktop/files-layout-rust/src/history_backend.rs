use super::*;

fn pin_backend(fixture: &Fixture, shell: &mut Child) -> Result<(i32, crate::pinned::Process)> {
    let pid = history_backend_pid(fixture, shell.id())?;
    let backend = crate::pinned::Process::pin(u32::try_from(pid)?)?;
    require(
        shell.try_wait()?.is_none() && history_backend_pid(fixture, shell.id())? == pid,
        "Files backend changed during lookup",
    )?;
    Ok((pid, backend))
}

pub(super) fn race(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    shell: usize,
    (second, third): (&str, &str),
) -> Result<()> {
    history_select(fixture)?;
    let before_race = fixture.state()?;
    let (_, held) = pin_backend(fixture, &mut children.0[shell])?;
    require(
        held.send(libc::SIGSTOP).is_ok(),
        "Cannot pause Files backend",
    )?;
    let race_requests = (|| -> Result<()> {
        history_navigate(fixture, second)?;
        history_navigate(fixture, third)?;
        Ok(())
    })();
    held.send(libc::SIGCONT)?;
    race_requests?;
    history_path(fixture, third)?;
    let race = fixture.state()?;
    require(
        race["history"].as_array().is_some_and(|items| {
            items.len() == before_race["historyIndex"].as_u64().unwrap_or(0) as usize + 2
        }),
        "Paused backend race committed intermediate route",
    )?;
    checks.push(
        "Actual paused backend response race commits only latest requested destination".to_owned(),
    );
    Ok(())
}

pub(super) fn stop(fixture: &Fixture, children: &mut Children, shell: usize) -> Result<Value> {
    let committed = fixture.state()?;
    let (backend, held) = pin_backend(fixture, &mut children.0[shell])?;
    require(
        held.send(libc::SIGKILL).is_ok(),
        "Cannot terminate Files backend",
    )?;
    wait("backend process termination", || {
        let status = fs::read_to_string(format!("/proc/{backend}/status"));
        Ok(status
            .as_ref()
            .map_or(true, |text| {
                text.lines()
                    .any(|line| line.starts_with("State:") && line.contains("(zombie)"))
            })
            .then_some(()))
    })?;
    // Process exit can precede the QML transport exit handler. Send F5 only
    // after Files has seen the disconnect and retired its old transport.
    history_wait(fixture, "Files acknowledged disconnection", |state| {
        state["backendReady"] == false && state["ready"] == false
    })?;
    Ok(committed)
}

pub(super) fn restart(
    fixture: &Fixture,
    checks: &mut Vec<String>,
    committed: &Value,
) -> Result<()> {
    fixture.key(&["-k", "F5"])?;
    history_wait(fixture, "backend reconnect", |v| v["ready"] == true)?;
    thread::sleep(Duration::from_millis(1000));
    let state = fixture.state()?;
    require(
        state["historyIndex"] == committed["historyIndex"]
            && state["selection"] == committed["selection"],
        "Reconnect changed committed entry",
    )?;
    checks.push(
        "Actual backend termination and keyboard reconnect retain committed entry state".to_owned(),
    );
    Ok(())
}

pub(super) fn no_filter(fixture: &Fixture) -> Result<()> {
    let before_overflow = fixture.state()?;
    require(
        before_overflow["presentation"]["query"] == "",
        "Overflow setup retained a filter query",
    )?;
    Ok(())
}

pub(super) fn select_all(fixture: &Fixture, children: &mut Children, pointer: usize) -> Result<()> {
    let row: Value = serde_json::from_str(&fixture.ipc("rowGeometry", &["0"])?)?;
    require(!row.is_null(), "Overflow setup has no visible row")?;
    let rect = fixture.window()?["rect"].clone();
    let x = rect["x"].as_f64().ok_or("Window x missing")?
        + row["x"].as_f64().ok_or("Row x missing")?
        + row["width"].as_f64().ok_or("Row width missing")? / 2.0;
    let y = rect["y"].as_f64().ok_or("Window y missing")?
        + row["y"].as_f64().ok_or("Row y missing")?
        + row["height"].as_f64().ok_or("Row height missing")? / 2.0;
    fixture.click(children, pointer, (x, y))?;
    fixture.key(&["-M", "ctrl", "a", "-m", "ctrl"])?;
    require(
        fixture.state()?["selectionCount"].as_u64().unwrap_or(0) > 512,
        "Select All did not exceed history bound",
    )?;
    Ok(())
}

pub(super) fn overflow(
    fixture: &Fixture,
    checks: &mut Vec<String>,
    second: &str,
    committed: &Value,
) -> Result<()> {
    history_navigate(fixture, second)?;
    history_path(fixture, second)?;
    fixture.key(&["-M", "alt", "-k", "Left", "-m", "alt"])?;
    history_path(
        fixture,
        committed["path"].as_str().ok_or("Committed path missing")?,
    )?;
    thread::sleep(Duration::from_millis(300));
    let overflow = fixture.state()?;
    require(
        overflow["selection"] == json!([])
            && overflow["presentation"]["current"].is_null()
            && overflow["warning"]
                .as_str()
                .is_some_and(|s| s.contains("selection")),
        "Large selection restored misleading subset",
    )?;
    checks.push("Large Select All restores no partial selection and reports explicit cleared-selection notice"
            .to_owned());
    Ok(())
}
