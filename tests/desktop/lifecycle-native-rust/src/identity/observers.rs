use super::*;

pub(super) fn hide_all(f: &mut Fixture, pid: u32, ids: &BTreeSet<String>) -> Result<()> {
    let mut all = Vec::new();
    Fixture::nodes(&f.tree()?, &mut all);
    for node in all
        .iter()
        .filter(|node| node["pid"] == pid && node["shell"] == "xdg_shell")
    {
        f.call(
            "swaymsg",
            &[&format!("[con_id={}]", node["id"]), "move scratchpad"],
        )?;
    }
    require(
        expected(f, pid)? == *ids,
        "Hiding altered stable identifiers",
    )?;
    Ok(())
}

pub(super) fn close_one(
    f: &mut Fixture,
    ids: &BTreeSet<String>,
    directory: &std::path::Path,
    pid: u32,
    (restarted_path, second_path): (&std::path::Path, &std::path::Path),
) -> Result<BTreeSet<String>> {
    fs::write(directory.join("command"), "close second")?;
    let remaining = wait("owned closure", || {
        let remaining = expected(f, pid)?;
        Ok((remaining.len() == 1 && remaining.is_subset(ids)).then_some(remaining))
    })?;
    observe(
        f,
        restarted_path,
        "restarted-hidden",
        &remaining,
        "closure-first-exact-set",
    )?;
    observe(
        f,
        second_path,
        "independent",
        &remaining,
        "closure-second-exact-set",
    )?;
    Ok(remaining)
}

pub(super) fn check_retired(
    remaining: &BTreeSet<String>,
    wire_clients: &[(usize, String, std::path::PathBuf)],
) -> Result<()> {
    for (_, target, output) in wire_clients {
        if !remaining.contains(target) {
            wait_true("closed actual retained resource rejected", || {
                Ok(output.join("result.json").is_file())
            })?;
            require(
                read(&output.join("result.json"))?["inertUnavailable"] == true,
                "Closed actual resource retained identity",
            )?;
        }
    }
    Ok(())
}

pub(super) fn stop_owner(
    f: &mut Fixture,
    owner: usize,
    pid: u32,
    restarted_path: &std::path::Path,
    second_path: &std::path::Path,
) -> Result<()> {
    f.stop(owner)?;
    wait_true("owned client fully retired", || {
        Ok(expected(f, pid)?.is_empty())
    })?;
    observe(
        f,
        restarted_path,
        "restarted-hidden",
        &BTreeSet::new(),
        "retired-first-empty",
    )?;
    observe(
        f,
        second_path,
        "independent",
        &BTreeSet::new(),
        "retired-second-empty",
    )?;
    Ok(())
}

pub(super) fn check_exits(
    f: &mut Fixture,
    wire_clients: &[(usize, String, std::path::PathBuf)],
) -> Result<()> {
    for (index, _, output) in wire_clients {
        wait_true("all actual retained resources rejected", || {
            Ok(output.join("result.json").is_file())
        })?;
        let status = wait("bounded protocol helper exit", || {
            Ok(f.processes[*index].0.try_wait()?)
        })?;
        require(status.success(), "Actual protocol helper failed")?;
    }
    Ok(())
}

pub(super) struct OwnedViews<'a> {
    pub ids: &'a BTreeSet<String>,
    pub directory: &'a std::path::Path,
    pub pid: u32,
}

pub(super) struct Observers {
    pub owner: usize,
    pub restarted: usize,
    pub second: usize,
}

pub(super) fn verify_retirement(
    f: &mut Fixture,
    OwnedViews {
        ids,
        directory,
        pid,
    }: OwnedViews<'_>,
    (restarted_path, second_path): (&std::path::Path, &std::path::Path),
    wire_clients: &[(usize, String, std::path::PathBuf)],
    Observers {
        owner,
        restarted,
        second,
    }: Observers,
) -> Result<BTreeSet<String>> {
    let remaining = close_one(f, ids, directory, pid, (restarted_path, second_path))?;

    check_retired(&remaining, wire_clients)?;

    stop_owner(f, owner, pid, restarted_path, second_path)?;

    check_exits(f, wire_clients)?;

    f.stop(restarted)?;
    f.stop(second)?;
    Ok(remaining)
}
