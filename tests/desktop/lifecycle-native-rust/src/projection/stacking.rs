use super::*;

fn has_pointer(inputs: &Value) -> bool {
    inputs.as_array().is_some_and(|rows| {
        rows.iter().any(|seat| {
            seat["devices"].as_array().is_some_and(|devices| {
                devices
                    .iter()
                    .any(|row| row["identifier"] == "0:0:wlr_virtual_pointer_v1")
            })
        })
    })
}

pub(super) fn close_sibling(f: &mut Fixture, id: u64, owned: &[Value]) -> Result<()> {
    require(
        view(f, id)?["name"] == "Lifecycle document 1",
        "Fixture first native surface must match instrumented client index",
    )?;
    let other = owned
        .iter()
        .find(|node| node["id"] != id)
        .and_then(|n| n["id"].as_u64())
        .ok_or("Second owned client")?;
    request(f, &format!("[con_id={other}] kill"), None)?;
    wait_true("closed sibling no longer a native view", || {
        Ok(!nodes(f)?.iter().any(|n| n["id"] == other))
    })?;
    let after_close = f.tree()?;
    save(
        &f.options.output.join("inactive-sibling-close.json"),
        &json!({"after":after_close,"workspace":current_workspace(f)?,"expectedFocused":id}),
    )?;
    require(
        current_workspace(f)?["name"] == "2" && focused(f)? == id,
        "Closing an inactive structural sibling changed projected focus/Space",
    )?;
    Ok(())
}

pub(super) fn launch_ordinary(
    f: &mut Fixture,
) -> Result<(std::path::PathBuf, std::path::PathBuf, u64, u64)> {
    let other_folder = f.options.output.join("other-client");
    fs::create_dir(&other_folder)?;
    let program = f.sibling("lifecycle-client")?;
    let process = f.launch(
        &program,
        &[
            other_folder.to_str().ok_or("Other client folder")?,
            "org.example.MruC",
            "--projection-input",
        ],
        "other-client.log",
    )?;
    let pid = f.processes[process].0.id();
    let views = wait("owned other application surfaces", || {
        let views = nodes(f)?
            .into_iter()
            .filter(|n| n["pid"] == pid && n["app_id"] == "org.example.MruC")
            .collect::<Vec<_>>();
        Ok((views.len() == 2).then_some(views))
    })?;
    let ordinary = views
        .iter()
        .find(|n| n["name"] == "Lifecycle document 1")
        .and_then(|n| n["id"].as_u64())
        .ok_or("Other document identity")?;
    let second = views
        .iter()
        .find(|n| n["id"] != ordinary)
        .and_then(|n| n["id"].as_u64())
        .ok_or("Other sibling")?;
    Ok((other_folder, program, ordinary, second))
}

pub(super) fn arrange(
    f: &mut Fixture,
    ordinary: u64,
    second: u64,
    other_folder: &std::path::Path,
) -> Result<()> {
    request(f, &format!("[con_id={second}] kill"), None)?;
    for action in [
        "floating enable",
        "resize set 400 300",
        "move position 100 150",
    ] {
        request(f, &format!("[con_id={ordinary}] {action}"), None)?;
    }
    wait_true(
        "owned ordinary floating client allocation agrees with native target",
        || {
            let node = view(f, ordinary)?;
            let allocation: Value =
                serde_json::from_slice(&fs::read(other_folder.join("allocation-0.json"))?)?;
            Ok(allocation["width"] == node["window_rect"]["width"]
                && allocation["height"] == node["window_rect"]["height"]
                && node["rect"]["x"] == 100
                && node["rect"]["y"]
                    .as_i64()
                    .zip(node["deco_rect"]["height"].as_i64())
                    .is_some_and(|(y, title)| y - title == 150))
        },
    )?;
    Ok(())
}

pub(super) fn launch_pointer(f: &mut Fixture) -> Result<(std::path::PathBuf, usize)> {
    let pointer = std::env::split_paths(std::ffi::OsStr::new(f.vars.get("PATH").ok_or("PATH")?))
        .map(|p| p.join("wlrctl"))
        .find(|p| p.is_file())
        .ok_or("Pinned pointer driver missing")?
        .canonicalize()?;
    require(
        pointer.starts_with("/nix/store"),
        "Immutable pointer driver required",
    )?;
    let driver = f.launch_input_args(&pointer, &["pointer", "move", "0", "0"], "pointer.log")?;
    {
        use std::io::Write;
        let pipe = f.processes[driver]
            .0
            .stdin
            .as_mut()
            .ok_or("Pointer handshake pipe")?;
        writeln!(pipe, "m 0 0")?;
        pipe.flush()?;
    }
    Ok((pointer, driver))
}

pub(super) fn wait_pointer(f: &mut Fixture) -> Result<()> {
    wait_true(
        "actual virtual pointer attached before establishing absolute origin",
        || {
            let inputs: Value =
                serde_json::from_str(&f.call("swaymsg", &["-t", "get_seats", "-r"])?)?;
            save(
                &f.options.output.join("pointer-input-readiness.json"),
                &inputs,
            )?;
            Ok(has_pointer(&inputs))
        },
    )?;
    request(f, "seat seat0 cursor set 0 0", None)?;
    Ok(())
}
