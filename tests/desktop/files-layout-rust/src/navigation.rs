use super::*;

pub(super) fn history_wait(
    fixture: &Fixture,
    label: &str,
    predicate: impl Fn(&Value) -> bool,
) -> Result<Value> {
    let result = wait(label, || {
        Ok(fixture.state().ok().filter(|state| predicate(state)))
    });
    if result.is_err() {
        if let Ok(state) = fixture.state() {
            let _ = fs::write(
                fixture.out.join("failure-state.json"),
                serde_json::to_vec_pretty(&state)?,
            );
        }
    }
    result
}
pub(super) fn history_path(fixture: &Fixture, path: &str) -> Result<Value> {
    history_wait(fixture, "Files history route", |state| {
        state["ready"] == true && state["path"] == path
    })
}
pub(super) fn history_offset(state: &Value, mode: &str, first: &str) -> Result<f64> {
    let scroll = &state["presentation"]["scroll"];
    if mode == "columns" {
        Ok(scroll["columns"]["columns"]
            .as_array()
            .ok_or("Columns missing")?
            .iter()
            .find(|column| column["path"] == first)
            .and_then(|column| column["offset"].as_f64())
            .unwrap_or(0.0))
    } else {
        scroll[mode]["offset"]
            .as_f64()
            .ok_or_else(|| fail("History viewport offset missing"))
    }
}
pub(super) fn history_backend_pid(fixture: &Fixture, shell: u32) -> Result<i32> {
    let children = fs::read_to_string(format!("/proc/{shell}/task/{shell}/children"))?;
    let backend = fixture
        .envs
        .get("LUMEN_FILES_BIN")
        .ok_or("Files backend binary missing")?
        .as_bytes();
    for pid in children.split_whitespace() {
        let command = fs::read(format!("/proc/{pid}/cmdline"))?;
        if command.windows(backend.len()).any(|slice| slice == backend) {
            return Ok(pid.parse()?);
        }
    }
    Err(fail("Quickshell Files backend child missing"))
}
pub(super) fn history_select(fixture: &Fixture) -> Result<()> {
    fixture.ipc("select", &[])?;
    Ok(())
}
pub(super) fn history_navigate(fixture: &Fixture, path: &str) -> Result<()> {
    fixture.ipc("navigate", &[path])?;
    Ok(())
}
