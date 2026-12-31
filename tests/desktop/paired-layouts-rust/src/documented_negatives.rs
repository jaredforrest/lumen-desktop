//! Finite negative cases required by the documented native paired contract.
use super::*;
const PAIR_ERROR: &str = "The selected windows cannot perform this paired layout action";
fn save(fixture: &Fixture<'_>, name: &str, value: &Value) -> Result<()> {
    fs::write(
        fixture.options.output.join(name),
        serde_json::to_vec_pretty(value)?,
    )?;
    Ok(())
}
fn pair_state(fixture: &Fixture<'_>, first: i64, second: i64) -> Result<Value> {
    Ok(
        json!({"first":fixture.required(first)?,"second":fixture.required(second)?,
                "parent":fixture.required_parent(first)?}),
    )
}
pub fn ratios(fixture: &Fixture<'_>, first: i64, second: i64) -> Result<()> {
    let mut receipts = Vec::new();
    for (index, value) in [
        "nan",
        "inf",
        "-inf",
        "0",
        "1",
        "-0.25",
        "1.25",
        "not-a-number",
        "0.5tail",
    ]
    .iter()
    .enumerate()
    {
        let before = pair_state(fixture, first, second)?;
        let command = fixture.rejected(
            &format!("lumen_pair ratio {first} {value}"),
            &format!("invalid-ratio-command-{index}.json"),
            PAIR_ERROR,
        )?;
        let after = pair_state(fixture, first, second)?;
        receipts.push(json!({"value":value,"command":command,"before":before,"after":after}));
        require(
            before == after,
            format!("Invalid ratio {value} changed native paired state"),
        )?;
    }
    save(fixture, "invalid-ratios.json", &json!(receipts))
}
pub fn survivor(fixture: &Fixture<'_>, window: i64) -> Result<()> {
    let before = fixture.required(window)?;
    require(
        before["lumen_pair"]["survivor"] == true && before["fullscreen_mode"] == 1,
        "Survivor negative subject is not a full-screen survivor",
    )?;
    let command = fixture.rejected(
        &format!("[con_id={window}] lumen_window minimize"),
        "survivor-minimize-command.json",
        "Window action is unavailable",
    )?;
    let after = fixture.required(window)?;
    save(
        fixture,
        "survivor-minimize-rejection.json",
        &json!({"before":before,"after":after,"command":command}),
    )?;
    require(
        before == after,
        "Rejected survivor minimize changed native state",
    )
}
pub fn no_focus(fixture: &mut Fixture<'_>, source: i64) -> Result<()> {
    fixture.yes(&format!("[con_id={source}] focus"))?;
    let before = fixture.required(source)?;
    require(
        before["focused"] == true,
        "No-focus test source is not actually focused",
    )?;
    let workspace = fixture.workspace(source)?;
    let newcomer = launch(fixture)?;
    let after = fixture.required(source)?;
    let mapped = fixture.required(newcomer)?;
    save(
        fixture,
        "unrelated-no-focus.json",
        &json!({"sourceBefore":before,"sourceAfter":after,"newcomer":mapped,"sourceWorkspace":workspace,
                "newWorkspace":fixture.workspace(newcomer)?}),
    )?;
    preserved(
        fixture, source, &before, &workspace, newcomer, &after, &mapped,
    )?;
    fixture.yes(&format!("[con_id={newcomer}] kill"))
}
fn relationship_window(fixture: &Fixture<'_>, title: &str, pid: u32) -> Result<Option<Value>> {
    Ok(find_node(&fixture.tree()?, &|node| {
        node["name"] == title && node["pid"] == pid
    }))
}
fn relationship_subjects(
    fixture: &Fixture<'_>,
    first: i64,
    second: i64,
    dialog: i64,
) -> Result<Value> {
    Ok(
        json!({"source":fixture.required(first)?,"other":fixture.required(second)?,"dialog":fixture.required(dialog)?}),
    )
}
pub fn relationships(fixture: &mut Fixture<'_>, anchor: i64) -> Result<()> {
    let (client, pid, old_owner, new_owner, initial_dialog) = subjects::launch(fixture)?;
    let (pair_workspace, dialog, original) = subjects::open(
        fixture,
        anchor,
        client,
        pid,
        old_owner,
        new_owner,
        initial_dialog,
    )?;
    let reparented = subjects::reparent(
        fixture,
        client,
        old_owner,
        new_owner,
        &pair_workspace,
        dialog,
    )?;
    subjects::verify(
        fixture,
        anchor,
        old_owner,
        new_owner,
        dialog,
        &original,
        &reparented,
    )?;
    modal::prepare(fixture, client, dialog)?;
    let (before, command, after) = modal::check(fixture, anchor, dialog)?;
    modal::clear(fixture, anchor, client, dialog, &before, &command, &after)?;
    modal::finish(fixture, anchor, client, pid, dialog)
}

fn launch(fixture: &mut Fixture<'_>) -> Result<i64> {
    fixture.launch_foot("pair-no-focus")?;
    let newcomer = id(&fixture
        .app("pair-no-focus")?
        .ok_or("No-focus window missing")?)?;
    Ok(newcomer)
}

fn preserved(
    fixture: &mut Fixture<'_>,
    source: i64,
    before: &Value,
    workspace: &str,
    newcomer: i64,
    after: &Value,
    mapped: &Value,
) -> Result<()> {
    require(
        after["focused"] == true
            && mapped["focused"] == false
            && fixture.workspace(newcomer)? != *workspace
            && fixture.required_parent(source)?["nodes"]
                .as_array()
                .is_some_and(|rows| rows.len() == 2)
            && before["lumen_pair"] == after["lumen_pair"],
        "Unrelated no-focus window stole focus or entered the pair",
    )?;
    Ok(())
}
mod modal;
mod subjects;
