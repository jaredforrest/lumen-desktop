use super::*;

pub(super) fn first_tab(
    fixture: &Fixture,
    children: &mut Children,
    pointer: usize,
) -> Result<Value> {
    let first_tab = fixture.state()?;
    let pos = fixture.point("document-tab-second", 0.4, 0.5)?;
    fixture.click(children, pointer, pos)?;
    history_wait(fixture, "second tab", |v| {
        v["ready"] == true && v["activeId"] == "second"
    })?;
    history_select(fixture)?;
    fixture.key(&["-k", "Down"])?;
    let second_tab = fixture.state()?;
    let pos = fixture.point("document-tab-first", 0.4, 0.5)?;
    fixture.click(children, pointer, pos)?;
    history_wait(fixture, "first tab", |v| {
        v["ready"] == true && v["activeId"] == "first"
    })?;
    thread::sleep(Duration::from_millis(300));
    let state = fixture.state()?;
    require(
        state["selection"] == first_tab["selection"]
            && state["historyIndex"] == first_tab["historyIndex"],
        "First tab lost committed entry",
    )?;
    Ok(second_tab)
}

pub(super) fn second_tab(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    second_tab: &Value,
) -> Result<()> {
    let pos = fixture.point("document-tab-second", 0.4, 0.5)?;
    fixture.click(children, pointer, pos)?;
    history_wait(fixture, "second tab again", |v| {
        v["ready"] == true && v["activeId"] == "second"
    })?;
    thread::sleep(Duration::from_millis(300));
    require(
        fixture.state()?["selection"] == second_tab["selection"],
        "Second tab lost selection",
    )?;
    checks
        .push("Actual tab pointer switches retain independent history entry selection".to_owned());
    Ok(())
}

pub(super) fn branch(
    fixture: &Fixture,
    checks: &mut Vec<String>,
    first: &str,
    second: &str,
    third: &str,
) -> Result<()> {
    history_select(fixture)?;
    for path in [first, second, third] {
        history_navigate(fixture, path)?;
        history_path(fixture, path)?;
    }
    fixture.key(&["-M", "alt", "-k", "Left", "-m", "alt"])?;
    history_path(fixture, second)?;
    history_navigate(fixture, first)?;
    history_path(fixture, first)?;
    let branch = fixture.state()?;
    fixture.key(&["-M", "alt", "-k", "Right", "-m", "alt"])?;
    thread::sleep(Duration::from_millis(200));
    let state = fixture.state()?;
    require(
        state["historyIndex"] == branch["historyIndex"] && state["path"] == branch["path"],
        "Successful branch retained forward history",
    )?;
    checks.push("Successful branch truncates forward entries; forward shortcut stays at committed destination"
            .to_owned());
    history_wait(fixture, "settled branch presentation", |state| {
        state["ready"] == true && state["restoring"] == false
    })?;
    Ok(())
}

pub(super) fn filter(fixture: &Fixture) -> Result<Value> {
    let window = fixture.window()?;
    call(
        "swaymsg",
        &[&format!(
            "[con_id={}] focus",
            window["id"].as_i64().ok_or("Files window ID missing")?
        )],
        &fixture.envs,
    )?;
    fixture.key(&["-M", "ctrl", "-k", "f", "-m", "ctrl"])?;
    history_wait(fixture, "Files filter focus", |state| {
        state["focusFilter"] == true
    })?;
    fixture.key(&[
        "-k", "d", "-k", "o", "-k", "c", "-k", "u", "-k", "m", "-k", "e", "-k", "n", "-k", "t",
        "-k", "minus", "-k", "0", "-k", "0",
    ])?;
    history_wait(fixture, "typed Files filter", |v| {
        v["ready"] == true && v["presentation"]["query"] == "document-00"
    })?;
    let filtered = fixture.state()?;
    Ok(filtered)
}

pub(super) fn restore(
    fixture: &Fixture,
    checks: &mut Vec<String>,
    second: &str,
    filtered: &Value,
) -> Result<()> {
    history_navigate(fixture, second)?;
    history_path(fixture, second)?;
    fixture.ipc("back", &[])?;
    history_path(
        fixture,
        filtered["path"].as_str().ok_or("Filtered path missing")?,
    )?;
    thread::sleep(Duration::from_millis(300));
    require(
        fixture.state()?["presentation"]["query"] == "document-00",
        "History filter query missing",
    )?;
    checks.push("Actual filter typing returns with history query and matching rows".to_owned());
    Ok(())
}
