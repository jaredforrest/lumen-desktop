use super::*;

pub(super) fn split_state(fixture: &Fixture) -> Result<Value> {
    Ok(serde_json::from_str(&fixture.ipc("splitState", &[])?)?)
}
pub(super) fn split_panes_inner(
    fixture: &Fixture,
    children: &mut Children,
    shell: usize,
    pointer: usize,
) -> Result<()> {
    let pref = preview::cases(fixture)?;
    let mut checks = Vec::new();
    preview::resize(fixture, children, pointer)?;
    let saved_preview = preview::keyboard(fixture, &pref, &mut checks)?;
    preview::escape(fixture, children, pointer, &pref, saved_preview)?;
    let node = preview::narrow(fixture, &mut checks, saved_preview)?;
    columns::setup(fixture, &node)?;
    columns::resize(fixture, children, pointer)?;
    let saved_column = columns::keyboard(fixture, &pref, &mut checks)?;
    columns::idle(fixture, &pref, &mut checks)?;
    columns::escape(fixture, children, pointer, &pref, saved_column)?;
    let saved_column = columns::limits(fixture, &pref, &mut checks)?;
    let original = scale::scale(fixture, &pref, &node, saved_column)?;
    scale::unscale(
        fixture,
        (&pref, &original),
        &mut checks,
        &node,
        saved_column,
    )?;
    reopen(
        fixture,
        children,
        shell,
        &mut checks,
        (saved_preview, saved_column),
    )?;
    split_report(fixture, &mut checks)
}

fn reopen(
    fixture: &Fixture,
    children: &mut Children,
    shell: usize,
    checks: &mut Vec<&'static str>,
    (saved_preview, saved_column): (i64, i64),
) -> Result<()> {
    fixture.screenshot("files-split-enlarged.png")?;
    fixture.invariant()?;
    let shell = &mut children.0[shell];
    unsafe { libc::killpg(shell.id() as i32, libc::SIGTERM) };
    let _ = shell.wait()?;
    children.launch(
        "quickshell",
        &["-p", fixture.qml.to_str().ok_or("QML path invalid")?],
        &fixture.envs,
        &fixture.out.join("shell-reopened.log"),
        false,
    )?;
    wait("reopened split preferences", || {
        Ok(split_state(fixture)
            .ok()
            .filter(|v| {
                v["ready"] == true
                    && v["preferredPreview"] == saved_preview
                    && v["preferredColumns"][0] == saved_column
            })
            .map(|_| ()))
    })?;
    checks.push("New Files process restores both split preferences from Rust backend");
    Ok(())
}

fn split_report(fixture: &Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    let log = format!(
        "{}\n{}",
        fs::read_to_string(fixture.out.join("shell.log"))?,
        fs::read_to_string(fixture.out.join("shell-reopened.log"))?
    );
    require(
        ![
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
        ]
        .iter()
        .any(|marker| log.contains(marker)),
        &format!("QML errors: {log}"),
    )?;
    fs::write(
        fixture.out.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"checks":checks,"final":split_state(fixture)?,
                    "scope":"Actual pointer and keyboard in isolated compositor with Rust Files preferences"}),
        )?,
    )?;
    println!("PASS native Files split pane layout regression");
    Ok(())
}
