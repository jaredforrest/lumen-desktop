use super::*;

pub(super) fn cases(fixture: &Fixture) -> Result<PathBuf> {
    let layout: Value = serde_json::from_str(&fixture.ipc("layoutCases", &[])?)?;
    require(
        layout["count"] == 144 && layout["errors"] == json!([]),
        &format!("File layout model cases failed: {layout}"),
    )?;
    let tabs: Value = serde_json::from_str(&fixture.ipc("tabCases", &[])?)?;
    require(
        tabs["errors"] == json!([]),
        &format!("Files tab model cases failed: {tabs}"),
    )?;
    let pref = PathBuf::from(
        fixture
            .envs
            .get("XDG_STATE_HOME")
            .ok_or("State home missing")?,
    )
    .join("lumen-desktop/session/files.json");
    Ok(pref)
}

pub(super) fn resize(fixture: &Fixture, children: &mut Children, pointer: usize) -> Result<()> {
    fixture.ipc("splitSetup", &["list", "true"])?;
    wait("preview visible", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| v["previewVisible"] == true)
            .map(|_| ()))
    })?;
    let initial = split_state(fixture)?["preferredPreview"]
        .as_i64()
        .ok_or("Preview preference missing")?;
    let point = fixture.point("files-preview-resize", 0.5, 0.5)?;
    fixture.drag(children, pointer, point, (-70.0, 0.0), false)?;
    wait("pointer preview width", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| {
                v["preferredPreview"]
                    .as_i64()
                    .is_some_and(|n| n >= initial + 65)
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
    let saved_preview = split_state(fixture)?["preferredPreview"]
        .as_i64()
        .ok_or("Preview width missing")?;
    fixture.key(&["-k", "Right"])?;
    wait("keyboard preview width", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| v["preferredPreview"] == saved_preview - 10)
            .map(|_| ()))
    })?;
    let saved_preview = saved_preview - 10;
    wait("persisted preview", || {
        Ok(fs::read(pref)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .filter(|v| v["previewWidth"] == saved_preview)
            .map(|_| ()))
    })?;
    fixture.invariant()?;
    checks.push("Actual preview pointer and keyboard resizing persists without changing selection");
    Ok(saved_preview)
}

pub(super) fn escape(
    fixture: &Fixture,
    children: &mut Children,
    pointer: usize,
    pref: &std::path::Path,
    saved_preview: i64,
) -> Result<()> {
    let original = fs::read(pref)?;
    let point = fixture.point("files-preview-resize", 0.5, 0.5)?;
    fixture.drag(children, pointer, point, (-40.0, 0.0), true)?;
    require(
        split_state(fixture)?["preferredPreview"] == saved_preview && fs::read(pref)? == original,
        "Canceled preview resize changed saved preference",
    )?;
    Ok(())
}

pub(super) fn narrow(
    fixture: &Fixture,
    checks: &mut Vec<&'static str>,
    saved_preview: i64,
) -> Result<Value> {
    let node = fixture.window()?;
    fixture.resize(&node["id"], 480, 600)?;
    wait("narrow preview", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| {
                v["previewVisible"] == false
                    && v["previewOpen"] == true
                    && v["previewMessage"].as_str().is_some_and(|s| !s.is_empty())
            })
            .map(|_| ()))
    })?;
    fixture.resize(&node["id"], 1200, 650)?;
    wait("restored preview", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| v["previewVisible"] == true && v["previewWidth"] == saved_preview)
            .map(|_| ()))
    })?;
    checks.push("Narrow window hides preview and restores persisted preferred width when widened");
    Ok(node)
}
