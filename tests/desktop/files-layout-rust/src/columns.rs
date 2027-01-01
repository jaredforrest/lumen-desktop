use super::*;

pub(super) fn setup(fixture: &Fixture, node: &Value) -> Result<()> {
    fixture.ipc("scale", &["1.5"])?;
    wait("text scale", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| v["scale"] == 1.5 && v["previewWidth"].as_i64().is_some_and(|n| n >= 240))
            .map(|_| ()))
    })?;
    fixture.ipc("splitSetup", &["columns", "false"])?;
    wait("columns loaded", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| v["columnsLoaded"] == true)
            .map(|_| ()))
    })?;
    fixture.resize(&node["id"], 720, 650)?;
    wait("column window", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| v["width"] == 720)
            .map(|_| ()))
    })?;
    Ok(())
}

pub(super) fn resize(fixture: &Fixture, children: &mut Children, pointer: usize) -> Result<()> {
    fixture.ipc("columnStart", &[])?;
    let point = fixture.point("files-column-resize-0", 0.5, 0.5)?;
    fixture.drag(children, pointer, point, (50.0, 0.0), false)?;
    wait("pointer column width", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| {
                v["preferredColumns"][0].as_i64().is_some_and(|n| n >= 330)
                    && v["columnX"].as_f64().is_some_and(|n| n < 1.0)
            })
            .map(|_| ()))
    })?;
    Ok(())
}

pub(super) fn keyboard(
    fixture: &Fixture,
    pref: &std::path::Path,
    checks: &mut Vec<&'static str>,
) -> Result<i64> {
    let saved_column = split_state(fixture)?["preferredColumns"][0]
        .as_i64()
        .ok_or("Column width missing")?;
    fixture.key(&["-k", "Right"])?;
    wait("keyboard column width", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| v["preferredColumns"][0] == saved_column + 10)
            .map(|_| ()))
    })?;
    let saved_column = saved_column + 10;
    wait("persisted column", || {
        Ok(fs::read(pref)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .filter(|v| v["columnWidths"][0] == saved_column)
            .map(|_| ()))
    })?;
    checks.push("First column pointer and keyboard resizing persists at 150 percent text scale");
    Ok(saved_column)
}

pub(super) fn idle(
    fixture: &Fixture,
    pref: &std::path::Path,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let idle_original = fs::read(pref)?;
    fixture.ipc("columnOffset", &["60"])?;
    wait("column offset", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| {
                v["columnX"]
                    .as_f64()
                    .is_some_and(|n| (n - 60.0).abs() < 1.0)
            })
            .map(|_| ()))
    })?;
    fixture.key(&["-k", "Escape"])?;
    require(
        split_state(fixture)?["columnX"]
            .as_f64()
            .is_some_and(|n| (n - 60.0).abs() < 1.0)
            && fs::read(pref)? == idle_original,
        "Idle Escape changed viewport or saved preference",
    )?;
    fixture.ipc("columnStart", &[])?;
    checks.push("Idle Escape preserves column viewport and preference bytes");
    Ok(())
}

pub(super) fn escape(
    fixture: &Fixture,
    children: &mut Children,
    pointer: usize,
    pref: &std::path::Path,
    saved_column: i64,
) -> Result<()> {
    let original = fs::read(pref)?;
    let point = fixture.point("files-column-resize-0", 0.5, 0.5)?;
    fixture.drag(children, pointer, point, (-45.0, 0.0), true)?;
    require(
        split_state(fixture)?["preferredColumns"][0] == saved_column && fs::read(pref)? == original,
        "Canceled column resize changed saved preference",
    )?;
    Ok(())
}

pub(super) fn limits(
    fixture: &Fixture,
    pref: &std::path::Path,
    checks: &mut Vec<&'static str>,
) -> Result<i64> {
    fixture.key(&["-k", "Home"])?;
    wait("column Home", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| v["preferredColumns"][0] == 300)
            .map(|_| ()))
    })?;
    fixture.key(&["-k", "End"])?;
    wait("column End", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| v["preferredColumns"][0].as_i64().is_some_and(|n| n >= 400))
            .map(|_| ()))
    })?;
    let saved_column = split_state(fixture)?["preferredColumns"][0]
        .as_i64()
        .ok_or("Column width missing")?;
    wait("persisted End", || {
        Ok(fs::read(pref)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .filter(|v| v["columnWidths"][0] == saved_column)
            .map(|_| ()))
    })?;
    checks.push("Escape, Home and End preserve column constraints and preference bytes");
    Ok(saved_column)
}
