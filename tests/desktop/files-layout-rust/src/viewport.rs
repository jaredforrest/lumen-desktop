use super::*;

pub(super) fn open(fixture: &Fixture, first: &str, number: &str) -> Result<()> {
    history_navigate(fixture, first)?;
    history_path(fixture, first)?;
    history_select(fixture)?;
    fixture.key(&["-M", "ctrl", "-k", number, "-m", "ctrl"])?;
    thread::sleep(Duration::from_millis(350));
    Ok(())
}

pub(super) fn scroll(fixture: &Fixture, children: &mut Children, pointer: usize) -> Result<()> {
    fixture.key(&["-k", "Up"])?;
    let row = wait("first visible Files row", || {
        Ok(
            serde_json::from_str::<Value>(&fixture.ipc("rowGeometry", &["0"])?)
                .ok()
                .filter(|value| !value.is_null()),
        )
    })?;
    let rect = fixture.window()?["rect"].clone();
    let coordinate = |axis: &str, dimension: &str| -> Result<f64> {
        Ok(rect[axis].as_f64().ok_or("Window coordinate missing")?
            + row[axis].as_f64().ok_or("Row coordinate missing")?
            + row[dimension].as_f64().ok_or("Row dimension missing")? / 2.0)
    };
    fixture.click(
        children,
        pointer,
        (coordinate("x", "width")?, coordinate("y", "height")?),
    )?;
    for _ in 0..45 {
        fixture.key(&["-k", "Down"])?;
    }
    Ok(())
}

pub(super) fn capture(fixture: &Fixture, first: &str, mode: &str) -> Result<Value> {
    let before = history_wait(fixture, "scrolled Files view", |state| {
        state["view"] == mode
            && state["selection"]
                .as_array()
                .is_some_and(|items| !items.is_empty())
            && history_offset(state, mode, first).is_ok_and(|offset| offset > 0.0)
    })?;
    require(
        before["selection"]
            .as_array()
            .is_some_and(|array| !array.is_empty())
            && before["view"] == mode,
        &format!("{mode} selection missing: {before}"),
    )?;
    Ok(before)
}

pub(super) fn set_preference(
    fixture: &Fixture,
    second: &str,
) -> Result<(PathBuf, std::time::SystemTime)> {
    history_navigate(fixture, second)?;
    history_path(fixture, second)?;
    fixture.key(&["-M", "ctrl", "-k", "2", "-m", "ctrl"])?;
    let preference = Path::new(
        fixture
            .envs
            .get("XDG_STATE_HOME")
            .ok_or("State home missing")?,
    )
    .join("lumen-desktop/session/files.json");
    wait("global list preference", || {
        let data = fs::read(&preference)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        Ok(data.filter(|v| v["view"] == "list").map(|_| ()))
    })?;
    let preference_time = fs::metadata(&preference)?.modified()?;
    Ok((preference, preference_time))
}

pub(super) fn back(
    fixture: &Fixture,
    first: &str,
    mode: &str,
    before: &Value,
) -> Result<(f64, Value)> {
    fixture.key(&["-M", "alt", "-k", "Left", "-m", "alt"])?;
    history_path(fixture, first)?;
    let initial = history_offset(before, mode, first)?;
    let after = history_wait(fixture, "restored Files viewport", |state| {
        state["ready"] == true
            && state["path"] == *first
            && state["view"] == mode
            && state["selection"] == before["selection"]
            && state["columnFacts"]
                .as_array()
                .is_some_and(|columns| columns.iter().all(|column| column["loaded"] == true))
            && history_offset(state, mode, first).is_ok_and(|offset| (initial - offset).abs() < 3.0)
    })?;
    fs::write(
        fixture.out.join(format!("history-{mode}.json")),
        serde_json::to_vec_pretty(&json!({"before":before,"after":after}))?,
    )?;
    require(
        after["selection"] == before["selection"] && after["view"] == mode,
        &format!("{mode} history presentation changed: {after}"),
    )?;
    Ok((initial, after))
}

pub(super) fn verify(
    first: &str,
    mode: &str,
    (preference, preference_time): (&std::path::Path, &std::time::SystemTime),
    initial: f64,
    after: &Value,
) -> Result<()> {
    let saved_preference: Value = serde_json::from_slice(&fs::read(preference)?)?;
    require(
        saved_preference["view"] == "list"
            && fs::metadata(preference)?.modified()? == *preference_time,
        "History restoration overwrote global view preference",
    )?;
    let restored = history_offset(after, mode, first)?;
    require(
        initial > 0.0 && (initial - restored).abs() < 3.0,
        &format!("{mode} viewport not restored: {initial} -> {restored}"),
    )?;
    Ok(())
}
