use super::*;

pub(super) fn launch_shell(f: &mut Fixture) -> Result<(std::path::PathBuf, usize)> {
    f.launch(
        Path::new("swaymsg"),
        &["-m", "-t", "subscribe", "[\"window\"]"],
        "native-window-events.log",
    )?;
    let qml = f.qml.clone();
    let desktop = f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().ok_or("QML path")?],
        "desktop.log",
    )?;
    wait_true("MRU observer ready", || Ok(state(f)?["available"] == true))?;
    // Keep a real virtual keyboard mapped before the switcher requests exclusive focus.
    f.launch(Path::new("wtype"), &["-s", "60000"], "keyboard.log")?;
    Ok((qml, desktop))
}

pub(super) fn launch_clients(f: &mut Fixture) -> Result<Vec<usize>> {
    let tool = f.sibling("lifecycle-client")?;
    let mut children = Vec::new();
    for (index, id) in IDS.iter().enumerate() {
        let root = f.options.output.join(format!("client-{index}"));
        fs::create_dir(&root)?;
        children.push(f.launch(
            &tool,
            &[root.to_str().ok_or("Client root")?, id],
            &format!("client-{index}.log"),
        )?);
        wait_true("independent native client windows", || {
            Ok(client(f, index)?["windows"] == 2)
        })?;
    }
    Ok(children)
}

pub(super) fn focus_sequence(f: &mut Fixture) -> Result<[&'static str; 3]> {
    // GTK window objects may exist before their surfaces have mapped. Require
    // both compositor observation and shell toplevel enumeration before focus.
    wait_true("all native application surfaces mapped", || {
        let value = state(f)?;
        Ok(IDS.iter().all(|id| {
            value["windows"].as_array().is_some_and(|windows| {
                windows
                    .iter()
                    .filter(|window| window.as_str() == Some(id))
                    .count()
                    == 2
            }) && value["apps"].as_array().is_some_and(|apps| {
                apps.iter()
                    .any(|app| app["appId"] == *id && app["windowCount"] == 2)
            })
        }))
    })?;
    for id in IDS {
        focus(f, id)?;
    }
    let expected = [IDS[2], IDS[1], IDS[0]];
    order(f, &expected)?;
    save(
        &f.options.output.join("mru-after-focus-sequence.json"),
        &state(f)?,
    )?;
    save(
        &f.options.output.join("native-before-zero-windows.json"),
        &f.tree()?,
    )?;
    Ok(expected)
}

pub(super) fn hide_middle(f: &mut Fixture, expected: &[&'static str; 3]) -> Result<Value> {
    fs::write(
        f.options.output.join("client-1/command"),
        "hide all windows",
    )?;
    wait_true("retained middle application has zero windows", || zero(f))?;
    save(
        &f.options.output.join("native-after-zero-windows.json"),
        &f.tree()?,
    )?;
    order(f, expected)?;
    let initial = state(f)?;
    require(
        initial["sessionEpoch"]
            .as_str()
            .is_some_and(|epoch| !epoch.is_empty()),
        "Observer compositor epoch missing",
    )?;
    Ok(initial)
}

pub(super) fn native_witnesses(f: &mut Fixture, children: &[usize]) -> Result<()> {
    let mut native = Vec::new();
    Fixture::nodes(&f.tree()?, &mut native);
    let captured: Vec<Value> = native
        .into_iter()
        .filter(|node| node["app_id"].as_str().is_some_and(|id| IDS.contains(&id)))
        .map(|node| json!({"conId":node["id"],"pid":node["pid"],"appId":node["app_id"]}))
        .collect();
    require(
        captured.iter().any(|node| node["appId"] == IDS[0])
            && captured.iter().any(|node| node["appId"] == IDS[2]),
        "Native application container witnesses missing",
    )?;
    for index in [0, 2] {
        require(
            captured.iter().any(|node| {
                node["appId"] == IDS[index]
                    && node["pid"] == f.processes[children[index]].0.id()
                    && node["conId"].as_u64().is_some()
            }),
            "Native MRU container PID differs from owned client",
        )?;
    }
    save(
        &f.options.output.join("mru-native-witnesses.json"),
        &json!(captured),
    )?;
    Ok(())
}
