use super::*;
pub(super) fn run(options: &Options) -> Result<()> {
    let mut fixture = Fixture::new(options)?;
    let (parent, panel, other) = ids(&fixture, options)?;
    let initial = context(&fixture, parent, panel)?;
    let mut checks = Vec::new();
    for target in [2, 0, 3, 1] {
        fixture.focus(target, None)?;
    }
    checks.push("Utility, document and other application receive their own actual keyboard input");

    adapter(&fixture, initial, parent, panel, other)?;
    checks.push("Independent adapter document association survives utility key focus without inventing an external \
        main document");

    modal(&mut fixture)?;
    checks.push(
        "Real xdg-dialog modal blocks only its parent branch; sibling document and other app remain independently key");

    reparent(&mut fixture)?;
    checks.push("Dynamic unset/reparent/set modal updates actual focus scope");

    unparent(&mut fixture, panel)?;
    pair_rejected(&mut fixture, panel, other)?;
    checks.push("Parentless modal dialog rejects paired-primary admission atomically");

    destroy_dialog(&mut fixture, other, panel)?;
    checks.push(
        "Removing dialog hint restores independent pairing eligibility without stale ownership",
    );

    close_parent(&mut fixture)?;
    checks.push(
        "Unparenting, dialog object destruction, parentless modal and live orphan panel retain exact protocol scope");

    close_panel(&mut fixture)?;
    checks.push("Destroyed modal and parent leave no stale focus target or application context");
    fs::write(
        options.output.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"checks":checks,
                    "scope":"Isolated native compositor, disposable Wayland clients and virtual keyboard only",
                    "effects":options.effects}),
        )?,
    )?;
    println!("PASS native parent/modal/key-window regression");
    Ok(())
}
fn ids(fixture: &Fixture, options: &Options) -> Result<(i64, i64, i64)> {
    let first = fixture.observed()?;
    fs::write(
        options.output.join("initial-tree.json"),
        serde_json::to_vec_pretty(&first)?,
    )?;
    let parent = id(first.get(&0).ok_or("Parent window missing")?)?;
    let panel = id(first.get(&2).ok_or("Utility panel missing")?)?;
    let other = id(first.get(&3).ok_or("Other app missing")?)?;
    require(
        first.get(&2).ok_or("Utility panel missing")?["lumen_relationships"]
            == json!({"version":1,"parent_supported":true,"parent":parent,"modal":null}),
        "Initial native parent metadata differs",
    )?;
    Ok((parent, panel, other))
}
fn context(fixture: &Fixture, parent: i64, panel: i64) -> Result<Value> {
    let initial = fixture.context("--tree-context-json", &fixture.tree()?)?;
    require(
        context_row(&initial, panel)?["application_hint"] == "org.example.Editor"
            && context_row(&initial, panel)?["context_window"].as_i64() == Some(parent),
        "Utility context did not inherit editor document",
    )?;
    require(
        initial
            .as_object()
            .is_some_and(|rows| rows.values().all(|row| row["main_window"].is_null())),
        "Native context invented a main document",
    )?;
    Ok(initial)
}
fn adapter(fixture: &Fixture, initial: Value, parent: i64, panel: i64, other: i64) -> Result<()> {
    let rows = initial
        .as_object()
        .ok_or("Native contexts object missing")?;
    let windows = rows.iter().map(|(key, value)| {
        Ok(json!({"id":key.parse::<i64>()?,"app_hint":value["application_hint"],"parent":value["parent"]}))
    }).collect::<Result<Vec<_>>>()?;
    let adapted = fixture.context(
        "--contexts-json",
        &json!({"windows":windows,"mainByApp":{"org.example.Editor":parent}}),
    )?;
    require(
        context_row(&adapted, panel)?["main_window"].as_i64() == Some(parent)
            && context_row(&adapted, other)?["main_window"].is_null(),
        "Adapter invented or lost document association",
    )?;
    Ok(())
}
use super::relationships::*;
