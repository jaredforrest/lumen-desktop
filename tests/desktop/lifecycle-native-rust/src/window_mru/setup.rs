use super::*;

pub(super) fn baseline_restart(
    f: &mut Fixture,
    desktop: usize,
    second: &Value,
    other: &Value,
) -> Result<()> {
    save(
        &f.options.output.join("baseline-expectation.json"),
        &json!({"expectedFailure":true,"scope":"Old title-only switcher dispatch baseline; independent exact conID \
            assertion, not final native-window API \
            acceptance","expectedSecondConId":second,"otherConId":other,"before":f.tree()?}),
    )?;
    f.stop(desktop)?;
    let qml = f.qml.clone();
    f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().ok_or("QML path")?],
        "desktop-restarted.log",
    )?;
    wait_true("baseline restarted shell maps duplicate surfaces", || {
        Ok(state(f)?["windows"]
            .as_array()
            .is_some_and(|rows| rows.iter().filter(|row| row["appId"] == APP).count() == 2))
    })?;
    Ok(())
}

pub(super) fn launch_desktop(f: &mut Fixture) -> Result<(std::path::PathBuf, usize)> {
    let qml = f.qml.clone();
    f.launch(
        Path::new("swaymsg"),
        &["-m", "-t", "subscribe", "[\"window\"]"],
        "native-window-events.log",
    )?;
    let desktop = f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().ok_or("QML path")?],
        "desktop.log",
    )?;
    wait_true("window MRU observer ready", || {
        Ok(state(f)?["available"] == true)
    })?;
    f.launch(Path::new("wtype"), &["-s", "60000"], "keyboard.log")?;
    Ok((qml, desktop))
}

pub(super) fn duplicate_windows(
    f: &mut Fixture,
) -> Result<(std::path::PathBuf, usize, Value, Value, Vec<Value>)> {
    let client = f.sibling("lifecycle-client")?;
    let root = f.options.output.join("duplicate-client");
    fs::create_dir(&root)?;
    let owner = f.launch(
        &client,
        &[
            root.to_str().ok_or("Client path")?,
            APP,
            "--duplicate-titles",
        ],
        "duplicate-client.log",
    )?;
    let mut initial = wait("two mapped duplicate-title owned surfaces", || {
        let rows = nodes(f, APP)?;
        Ok((rows.len() == 2
            && rows.iter().all(|r| {
                r["name"] == "Duplicate document" && r["pid"] == f.processes[owner].0.id()
            }))
        .then_some(rows))
    })?;
    initial.sort_by_key(|node| node["id"].as_u64());
    let first = initial[0]["id"].clone();
    let second = initial[1]["id"].clone();
    Ok((client, owner, first, second, initial))
}

pub(super) fn other_application(
    f: &mut Fixture,
    client: &std::path::Path,
) -> Result<(usize, Value)> {
    let other_root = f.options.output.join("other-client");
    fs::create_dir(&other_root)?;
    let other = f.launch(
        client,
        &[other_root.to_str().ok_or("Other path")?, OTHER],
        "other-client.log",
    )?;
    let other_id = wait("other owned application mapped", || {
        Ok(nodes(f, OTHER)?
            .into_iter()
            .find(|r| r["pid"] == f.processes[other].0.id())
            .map(|r| r["id"].clone()))
    })?;
    Ok((other, other_id))
}

pub(super) fn seed(f: &mut Fixture, first: &Value, second: &Value, other_id: &Value) -> Result<()> {
    // Seed a deliberately non-creation order. Titles are identical and cannot
    // establish which native surface the later switcher decision owns.
    focus(f, first)?;
    if f.options.scenario != "window-mru-baseline" {
        // The initial map can already rank the second surface first. Observe
        // the first edge before requesting the second, so a stale preseed rank
        // cannot acknowledge the new focus receipt.
        backing(f, first)?;
    }
    focus(f, second)?;
    if f.options.scenario != "window-mru-baseline" {
        backing(f, second)?;
    }
    focus(f, other_id)?;
    Ok(())
}

pub(super) fn capture_witnesses(
    f: &mut Fixture,
    other_id: &Value,
    second: &Value,
    first: &Value,
    owner: usize,
) -> Result<(Value, Value)> {
    wait_true(
        "observer acknowledges other source after seeded window order",
        || Ok(state(f)?["nativeFocused"]["conId"] == *other_id),
    )?;
    recovery_evidence(f, "seeded")?;
    let witness = capture(f, second, f.processes[owner].0.id())?;
    let first_witness = capture(f, first, f.processes[owner].0.id())?;
    Ok((witness, first_witness))
}

pub(super) fn cancel_preview(
    f: &mut Fixture,
    initial: &[Value],
    witness: &Value,
    first_witness: &Value,
    other_id: &Value,
) -> Result<()> {
    require(
        witness["foreignId"] != first_witness["foreignId"],
        "Duplicate native windows share foreign ID",
    )?;
    save(
        &f.options.output.join("window-mru-before.json"),
        &json!({"first":first_witness,"second":witness,"native":initial,"state":state(f)?}),
    )?;
    select(f)?;
    physical(f, "Escape")?;
    wait_true("physical preview Escape releases capture", || {
        Ok(state(f)?["switcher"]["visible"] == false)
    })?;
    require(
        focused(f)?["id"] == *other_id,
        "Preview Escape changed native focus",
    )?;
    Ok(())
}
