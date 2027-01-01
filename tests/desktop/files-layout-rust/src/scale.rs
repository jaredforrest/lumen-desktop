use super::*;

pub(super) fn scale(
    fixture: &Fixture,
    pref: &std::path::Path,
    node: &Value,
    saved_column: i64,
) -> Result<Vec<u8>> {
    let original = fs::read(pref)?;
    call(
        "swaymsg",
        &["output", "HEADLESS-1", "scale", "1.5"],
        &fixture.envs,
    )?;
    wait("fractional output scale", || {
        let outputs: Value = serde_json::from_str(&call(
            "swaymsg",
            &["-r", "-t", "get_outputs"],
            &fixture.envs,
        )?)?;
        Ok(outputs
            .as_array()
            .and_then(|items| {
                items
                    .iter()
                    .find(|v| v["name"] == "HEADLESS-1" && v["scale"] == 1.5)
            })
            .map(|_| ()))
    })?;
    fixture.resize(&node["id"], 600, 600)?;
    wait("scaled narrow window", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| v["width"] == 600)
            .map(|_| ()))
    })?;
    require(
        split_state(fixture)?["preferredColumns"][0] == saved_column && fs::read(pref)? == original,
        "Output scale changed saved column width",
    )?;
    Ok(original)
}

pub(super) fn unscale(
    fixture: &Fixture,
    (pref, original): (&std::path::Path, &[u8]),
    checks: &mut Vec<&'static str>,
    node: &Value,
    saved_column: i64,
) -> Result<()> {
    let handle: Value =
        serde_json::from_str(&fixture.ipc("geometry", &["files-column-resize-0"])?)?;
    require(
        handle["x"].as_f64().unwrap_or(9999.0) + handle["width"].as_f64().unwrap_or(9999.0)
            <= fixture.state()?["width"].as_f64().unwrap_or(0.0) - 8.0,
        "Column divider left visible window",
    )?;
    call(
        "swaymsg",
        &["output", "HEADLESS-1", "scale", "1"],
        &fixture.envs,
    )?;
    fixture.resize(&node["id"], 720, 650)?;
    wait("unscaled window", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| v["width"] == 720)
            .map(|_| ()))
    })?;
    require(
        split_state(fixture)?["preferredColumns"][0] == saved_column
            && fs::read(pref)? == *original,
        "Restoring output scale changed preference",
    )?;
    checks.push("Fractional output scale and resize retain preferred column width");
    Ok(())
}
