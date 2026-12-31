use super::*;

pub(super) fn pinned_shell(f: &mut Fixture) -> Result<std::path::PathBuf> {
    let quickshell = env::split_paths(std::ffi::OsStr::new(
        f.vars.get("PATH").ok_or("Runtime PATH")?,
    ))
    .map(|folder| folder.join("quickshell"))
    .find(|path| path.is_file())
    .ok_or("Runtime Quickshell")?
    .canonicalize()?;
    require(
        quickshell.starts_with("/nix/store"),
        "Immutable Quickshell required",
    )?;
    let lifecycle_log = quickshell
        .parent()
        .and_then(Path::parent)
        .ok_or("Quickshell package root")?
        .join("share/lumen-desktop/toplevel-identity-lifecycle-test.log");
    fs::copy(
        lifecycle_log,
        f.options
            .output
            .join("quickshell-identity-lifecycle-test.log"),
    )?;
    Ok(quickshell)
}

pub(super) fn owned_windows(
    f: &mut Fixture,
) -> Result<(std::path::PathBuf, usize, u32, BTreeSet<String>)> {
    let directory = f.options.output.join("owned-client");
    fs::create_dir(&directory)?;
    let client = f.sibling("lifecycle-client")?;
    let owner = f.launch(
        &client,
        &[
            directory.to_str().ok_or("Client path")?,
            "org.example.IdentityFixture",
            "--duplicate-titles",
        ],
        "client.log",
    )?;
    let pid = f.processes[owner].0.id();
    let ids = wait("owned duplicate-title native views", || {
        let ids = expected(f, pid)?;
        Ok((ids.len() == 2).then_some(ids))
    })?;
    Ok((directory, owner, pid, ids))
}

pub(super) fn wire_connections(
    f: &mut Fixture,
    ids: &BTreeSet<String>,
) -> Result<(std::path::PathBuf, Vec<(usize, String, std::path::PathBuf)>)> {
    let wire = fs::canonicalize(
        env::var_os("LUMEN_IDENTITY_WIRE").ok_or("Pinned LUMEN_IDENTITY_WIRE client required")?,
    )?;
    require(
        wire.starts_with("/nix/store") && wire.is_file(),
        "Immutable identity wire client required",
    )?;
    let mut wire_clients = Vec::new();
    for (target_number, target) in ids.iter().enumerate() {
        for connection in 0..2 {
            let output = f
                .options
                .output
                .join(format!("wire-{target_number}-{connection}"));
            let index = f.launch(
                &wire,
                &[target, output.to_str().ok_or("Wire output")?],
                &format!("wire-{target_number}-{connection}.log"),
            )?;
            wait_true("real foreign resource ready", || {
                Ok(output.join("ready.json").is_file())
            })?;
            require(
                read(&output.join("ready.json"))?["identifier"] == *target,
                "Wire target identity changed",
            )?;
            wire_clients.push((index, target.clone(), output));
        }
    }
    Ok((wire, wire_clients))
}

pub(super) fn missing_capability(
    f: &mut Fixture,
    ids: &BTreeSet<String>,
    owner: usize,
    pid: u32,
    quickshell: &std::path::Path,
) -> Result<()> {
    let (observer, path) = start_observer(f, "observer-absent", "missing-capability")?;
    let value = wait("missing optional capability remains empty", || {
        let value = state(f, &path)?;
        let rows = value["windows"].as_array().ok_or("Observer windows")?;
        Ok(
            (rows.len() == ids.len() && rows.iter().all(|row| row["identifier"] == ""))
                .then_some(value),
        )
    })?;
    save(&f.options.output.join("missing-capability.json"), &value)?;
    f.stop(observer)?;
    f.stop(owner)?;
    return save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"missingCapability":true,"ownedPid":pid,"quickshell":quickshell,"scope":"Actual patched \
            Quickshell connected to an older provider exposes empty optional identifiers for all owned windows; \
            switcher fallback separately covered by actual command fixture"}),
    );
}
