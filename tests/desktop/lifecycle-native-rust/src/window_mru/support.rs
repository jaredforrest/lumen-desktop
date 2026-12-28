use super::*;

pub(super) fn state(f: &Fixture) -> Result<Value> {
    f.state("windowMruAudit", "last-window-mru.json")
}
pub(super) fn recovery_evidence(f: &Fixture, stage: &str) -> Result<()> {
    let directory = f.runtime.join("lumen-application-observations");
    let mut records = Vec::new();
    if directory.exists() {
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "json") {
                records.push(read(&path)?);
            }
        }
    }
    save(
        &f.options
            .output
            .join(format!("window-mru-recovery-{stage}.json")),
        &json!({"records":records}),
    )
}
pub(super) fn nodes(f: &Fixture, id: &str) -> Result<Vec<Value>> {
    let mut all = Vec::new();
    Fixture::nodes(&f.tree()?, &mut all);
    Ok(all
        .into_iter()
        .filter(|n| n["app_id"] == id && n["shell"] == "xdg_shell" && n["window"].is_null())
        .collect())
}
pub(super) fn focused(f: &Fixture) -> Result<Value> {
    let mut all = Vec::new();
    Fixture::nodes(&f.tree()?, &mut all);
    all.into_iter()
        .find(|n| n["focused"] == true && n["shell"] == "xdg_shell")
        .ok_or_else(|| "No focused native client".into())
}
pub(super) fn focus(f: &Fixture, id: &Value) -> Result<()> {
    let number = id.as_u64().ok_or("Native container ID")?;
    f.call("swaymsg", &[&format!("[con_id={number}]"), "focus"])?;
    wait_true("exact native container focus", || {
        Ok(focused(f)?["id"] == *id)
    })
}
pub(super) fn capture(f: &Fixture, con: &Value, pid: u32) -> Result<Value> {
    wait("exact conID/foreignID/process observer binding", || {
        Ok(state(f)?["nativeWindows"]
            .as_array()
            .and_then(|rows| {
                rows.iter().find(|row| {
                    row["conId"] == *con
                        && row["appId"] == APP
                        && row["foreignId"].as_str().is_some_and(|id| !id.is_empty())
                        && row["instanceId"].as_str().is_some_and(|id| !id.is_empty())
                })
            })
            .cloned()
            .filter(|_| {
                nodes(f, APP).is_ok_and(|rows| {
                    rows.iter()
                        .any(|row| row["id"] == *con && row["pid"] == pid)
                })
            }))
    })
}
pub(super) fn picker(f: &Fixture, action: &str) -> Result<Value> {
    Ok(serde_json::from_str(&f.ipc(
        "desktop",
        "appSwitcher",
        &[action],
    )?)?)
}
pub(super) fn backing(f: &Fixture, con: &Value) -> Result<()> {
    wait_true(
        "observer records exact application backing-window MRU",
        || {
            Ok(state(f)?["nativeWindows"]
                .as_array()
                .and_then(|rows| rows.iter().find(|row| row["appId"] == APP))
                .is_some_and(|row| row["conId"] == *con))
        },
    )
}
pub(super) fn select(f: &Fixture) -> Result<Value> {
    let mut value = picker(f, "begin")?;
    let count = value["items"].as_array().ok_or("Switcher items")?.len();
    for _ in 0..count {
        if value["key"] == APP {
            return Ok(value);
        }
        value = picker(f, "next")?;
    }
    Err("Captured application absent from switcher".into())
}
pub(super) fn physical(f: &Fixture, key: &str) -> Result<()> {
    let ready = wait(
        "actual switcher keyboard activation before physical key",
        || {
            let observed = state(f)?;
            Ok((observed["switcher"]["keyboardReady"] == true).then_some(observed))
        },
    )?;
    let mut ordinal = 1;
    for entry in fs::read_dir(&f.options.output)? {
        if entry?
            .file_name()
            .to_string_lossy()
            .starts_with("physical-key-")
        {
            ordinal += 1;
        }
    }
    save(
        &f.options
            .output
            .join(format!("physical-key-{ordinal:02}.json")),
        &json!({"key":key,"argv":["wtype","-k",key],"readiness":ready,"nativeTree":f.tree()?}),
    )?;
    f.call("wtype", &["-k", key])?;
    Ok(())
}
pub(super) fn retire(f: &Fixture, command: &str) -> Result<()> {
    let root = f.options.output.join("duplicate-client");
    let before = read(&root.join("client-state.json"))?["generation"]
        .as_u64()
        .ok_or("Client generation")?;
    fs::write(root.join("command"), command)?;
    wait_true("exact owned GTK window replacement", || {
        Ok(read(&root.join("client-state.json"))?["generation"] == before + 1)
    })
}
pub(super) fn closed(f: &Fixture, con: &Value) -> Result<()> {
    wait_true("captured native container retired", || {
        Ok(!nodes(f, APP)?.iter().any(|row| row["id"] == *con))
    })
}
pub(super) fn same_capture(before: &Value, after: &Value) -> Result<()> {
    for key in [
        "conId",
        "foreignId",
        "appId",
        "instanceId",
        "epoch",
        "groupInstances",
    ] {
        require(
            !before[key].is_null() && before[key] == after[key],
            format!("Native window capture changed {key}"),
        )?;
    }
    Ok(())
}
pub(super) fn observation(f: &Fixture) -> Result<Value> {
    Ok(serde_json::from_str(&f.ipc(
        "windowMruAudit",
        "observation",
        &[],
    )?)?)
}
