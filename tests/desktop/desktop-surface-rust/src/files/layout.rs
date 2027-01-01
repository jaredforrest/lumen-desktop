use super::*;

pub(super) fn move_item(f: &mut Fixture, qml: &std::path::Path) -> Result<Value> {
    pause(700);
    let before = at(&state(f, qml)?["items"], 1)?.clone();
    require(
        before["row"]["name"] == "one.txt",
        "Wrong initial desktop row",
    )?;
    gesture(
        f,
        &[
            ("p", 150),
            ("m -40 20", 150),
            ("m -280 120", 250),
            ("r", 250),
        ],
    )?;
    let value = state(f, qml)?;
    save(&f.options.output.join("drag-state.json"), &value)?;
    wait_true("Freeform desktop position", || {
        Ok(has_position(&state(f, qml)?))
    })?;
    Ok(before)
}

pub(super) fn verify_item(
    f: &mut Fixture,
    one: &std::path::Path,
    qml: &std::path::Path,
    before: &Value,
) -> Result<Value> {
    let dragged = at(&state(f, qml)?["items"], 1)?.clone();
    require(
        number(&dragged["x"])? < number(&before["x"])? - 200.0
            && number(&dragged["y"])? > number(&before["y"])? + 70.0,
        "Freeform drag did not move expected item",
    )?;
    require(
        fs::read_to_string(one)? == "Disposable desktop fixture",
        "Freeform drag changed file",
    )?;
    f.screenshot("dragged.png", false)?;
    Ok(dragged)
}

pub(super) fn move_selection(f: &mut Fixture, qml: &std::path::Path) -> Result<Value> {
    ipc(f, qml, "selectAll", &[])?;
    pause(700);
    let old = state(f, qml)?;
    let rect = &old["geometry"];
    let target = at(&old["items"], 1)?;
    f.cursor(
        (number(&rect["x"])? + number(&target["x"])? + 50.0) as i64,
        (number(&rect["y"])? + number(&target["y"])? + 40.0) as i64,
    )?;
    gesture(
        f,
        &[
            ("m 1 1", 150),
            ("p", 150),
            ("m -30 20", 150),
            ("m -150 100", 200),
            ("r", 0),
        ],
    )?;
    wait_true("Multi-item positions", || {
        Ok(state(f, qml)?["layout"]["positions"]
            .as_object()
            .is_some_and(|map| map.len() == 2))
    })?;
    Ok(old)
}

pub(super) fn verify_delta(
    folder: &std::path::Path,
    one: &std::path::Path,
    (a, a_old): (&Value, &Value),
    (b, b_old): (&Value, &Value),
) -> Result<()> {
    let dx = number(&a["x"])? - number(&a_old["x"])?;
    let dy = number(&a["y"])? - number(&a_old["y"])?;
    require(dx < -50.0 && dy > 50.0, "Multi-drag offset")?;
    require(
        ((number(&b["x"])? - number(&b_old["x"])?) - dx).abs() < 1.0
            && ((number(&b["y"])? - number(&b_old["y"])?) - dy).abs() < 1.0,
        "Multi-drag did not preserve offsets",
    )?;
    require(
        folder.is_dir() && fs::read_to_string(one)? == "Disposable desktop fixture",
        "Multi-drag changed originals",
    )?;
    Ok(())
}

pub(super) fn verify_selection(
    f: &mut Fixture,
    folder: &std::path::Path,
    one: &std::path::Path,
    qml: &std::path::Path,
    old: &Value,
) -> Result<Value> {
    let moved = state(f, qml)?;
    let a = at(&moved["items"], 0)?;
    let a_old = at(&old["items"], 0)?;
    let b = at(&moved["items"], 1)?;
    let b_old = at(&old["items"], 1)?;
    layout::verify_delta(folder, one, (a, a_old), (b, b_old))?;

    let dragged = b.clone();
    f.screenshot("multi-dragged.png", false)?;
    Ok(dragged)
}

pub(super) fn click_through(f: &mut Fixture, qml: &std::path::Path) -> Result<()> {
    f.cursor(400, 500)?;
    gesture(f, &[("m 1 1", 150), ("p", 150), ("r", 150)])?;
    wait_true("Desktop click-through", || {
        Ok(state(f, qml)?["backgroundClicks"] == 1)
    })?;
    ipc(f, qml, "select", &["1"])?;
    Ok(())
}
