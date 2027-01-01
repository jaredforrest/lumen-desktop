use super::*;

pub(super) fn audit(f: &Fixture) -> Result<Value> {
    Ok(serde_json::from_str(&f.ipc(
        "projectionAudit",
        "status",
        &[],
    )?)?)
}
pub(super) fn clicks(folder: &std::path::Path) -> Result<usize> {
    let file = folder.join("clicks.jsonl");
    if !file.exists() {
        return Ok(0);
    }
    let bytes = fs::read(file)?;
    require(bytes.len() < 65536, "Pointer journal bound")?;
    let text = std::str::from_utf8(&bytes)?;
    let rows = text
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    require(
        rows.iter().all(|row| row["index"] == 0),
        "Unexpected owned GTK pointer recipient",
    )?;
    // Synthetic double/triple-click notifications are not additional presses.
    // The owned EventBox stops propagation; retain every raw callback.
    let mut presses = 0;
    for row in rows {
        require(
            row["time"].as_u64().is_some() && row["button"] == 1 && row["type"].is_string(),
            "Invalid owned pointer event facts",
        )?;
        if row["type"] == "ButtonPress" {
            presses += 1;
        }
    }
    Ok(presses)
}
pub(super) fn click(
    f: &mut Fixture,
    pointer: usize,
    position: &mut (i64, i64),
    point: (i64, i64),
    ClickTarget {
        folder,
        expected,
        id,
        label,
    }: ClickTarget<'_>,
) -> Result<()> {
    use std::io::Write;
    let pipe = f.processes[pointer]
        .0
        .stdin
        .as_mut()
        .ok_or("Pointer pipe")?;
    let command = format!(
        "m {} {}\np\nr\n",
        point.0 - position.0,
        point.1 - position.1
    );
    pipe.write_all(command.as_bytes())?;
    pipe.flush()?;
    *position = point;
    wait_true(label, || {
        let tree = f.tree()?;
        let count = clicks(folder)?;
        save(
            &f.options.output.join(format!("pointer-{label}.json")),
            &json!({"command":command,"point":[point.0,point.1],"count":count,"expected":expected,"tree":tree,
                "seats":serde_json::from_str::<Value>(&f.call("swaymsg", &["-t","get_seats","-r"])?)?,
                "pointerExited":f.processes[pointer].0.try_wait()?.map(|status|status.to_string())}),
        )?;
        Ok(count == expected && focused(f)? == id && current_workspace(f)?["name"] == "2")
    })
}
pub(super) fn switch_restore(f: &Fixture, id: u64, label: &str) -> Result<Value> {
    switch_to(f, id, APP, label, true)
}
pub(super) fn switch_to(
    f: &Fixture,
    id: u64,
    app: &str,
    label: &str,
    native: bool,
) -> Result<Value> {
    let before = audit(f)?;
    let choice: Value = serde_json::from_str(&f.ipc("projectionAudit", "switchTo", &[app])?)?;
    save(
        &f.options.output.join(format!("{label}-begin.json")),
        &json!({"before":before,"choice":choice,"tree":f.tree()?}),
    )?;
    require(
        choice["foreignId"] == view(f, id)?["foreign_toplevel_identifier"]
            && (!native || choice["before"]["nativeCapture"]["conId"] == id),
        "Global switcher did not freeze exact native projected window",
    )?;
    wait(label, || {
        let state = audit(f)?;
        let tree = f.tree()?;
        save(
            &f.options.output.join(format!("{label}-latest.json")),
            &json!({"audit":state,"tree":tree}),
        )?;
        Ok((state["switcher"]["phase"] == "committed"
            && focused(f).ok() == Some(id)
            && view(f, id)?["visible"] == true)
            .then_some(tree))
    })
}
