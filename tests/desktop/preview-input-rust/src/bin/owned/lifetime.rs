use super::*;

pub(super) fn current(t: &mut Test) -> Result<(PathBuf, PathBuf, PathBuf, Value)> {
    let quick_resource = PathBuf::from(
        t.results.last().ok_or("quick resource")?["before"]["result"]["resourcePath"]
            .as_str()
            .ok_or("quick resource path")?,
    );
    let obsolete = PathBuf::from(
        t.results[1]["before"]["result"]["resourcePath"]
            .as_str()
            .ok_or("obsolete Files resource")?,
    );
    let target = t.docs.join("image.png");
    t.call("refreshRows", &[])?;
    t.wait_state("files", "current Files rows", |v| v["ready"] == true)?;
    t.call("restartFilesPreview", &[&s(&target)])?;
    t.wait_state("files", "current Files independent lease", |v| {
        v["result"]["type"] == "image" && v["result"]["sourcePath"] == s(&target)
    })?;
    t.call("release", &["files"])?;
    let current = t.wait_state("files", "current Files source loaded", |v| {
        v["imageStatus"] == 1 && v["source"] == v["result"]["uri"]
    })?;
    Ok((quick_resource, obsolete, target, current))
}

pub(super) fn wait_retirement(obsolete: &std::path::Path, current: &Value) -> Result<PathBuf> {
    let files_resource = PathBuf::from(
        current["result"]["resourcePath"]
            .as_str()
            .ok_or("Files resource")?,
    );
    ensure(
        files_resource != *obsolete,
        "Files resource reused retired lease",
    )?;
    wait("old unselected Files lease retired", 20, || {
        Ok((!obsolete.exists()).then_some(()))
    })?;
    Ok(files_resource)
}

pub(super) fn close(t: &mut Test, quick_resource: &std::path::Path) -> Result<()> {
    t.focus("Quick Look")?;
    t.key(&["-k", "Escape"])?;
    t.wait_state("quick", "utility keyboard close", |v| {
        v["visible"] == false && v["source"] == ""
    })?;
    wait("utility resource retirement", 20, || {
        Ok((!quick_resource.exists()).then_some(()))
    })?;
    Ok(())
}

pub(super) fn verify_files(
    t: &mut Test,
    out: &std::path::Path,
    obsolete: &std::path::Path,
    current: &Value,
    files_resource: &std::path::Path,
) -> Result<()> {
    let after_files = t.state("files")?;
    fs::write(
        out.join("owner-debug.json"),
        serde_json::to_vec_pretty(
            &json!({"before":current,"after":after_files,"expected":s(files_resource)}),
        )?,
    )?;
    ensure(
        files_resource.exists(),
        "Utility cleanup removed another live resource",
    )?;
    ensure(
        after_files["source"] == current["source"]
            && after_files["result"]["sourceToken"] == current["result"]["sourceToken"],
        "Utility changed Files token",
    )?;
    fs::write(
        out.join("independent-owner.json"),
        serde_json::to_vec_pretty(
            &json!({"before":current,"after":after_files,"obsoleteRetired":s(obsolete)}),
        )?,
    )?;
    t.check("Physical Escape retires utility sources/resources while preserving exact current Files source and token; \
        old unselected lease retires");
    Ok(())
}

pub(super) fn reopen(
    t: &mut Test,
    quick_resource: &std::path::Path,
    target: &std::path::Path,
) -> Result<PathBuf> {
    image(target, 320, 240, [255, 0, 0])?;
    t.call("refreshRows", &[])?;
    t.wait_state("files", "directory refresh", |v| v["ready"] == true)?;
    t.call("startPreview", &["quick", &s(target)])?;
    let fresh = t.wait_state("quick", "fresh utility", |v| v["result"]["type"] == "image")?;
    let fresh_resource = PathBuf::from(
        fresh["result"]["resourcePath"]
            .as_str()
            .ok_or("fresh resource")?,
    );
    ensure(
        fresh_resource != *quick_resource && fresh_resource.exists(),
        "Fresh utility reused retired lease",
    )?;
    t.call("release", &["quick"])?;
    t.wait_state("quick", "fresh utility image", |v| v["imageStatus"] == 1)?;
    t.check("Reopened utility receives a fresh observed snapshot and provider lifetime");
    Ok(fresh_resource)
}

pub(super) fn crash(t: &mut Test, files_resource: &std::path::Path) -> Result<()> {
    let (files_pid, files_start) = resource_pid(files_resource)?;
    let task = Process::pin(files_pid)?;
    ensure(
        stat_start(files_pid)? == files_start,
        "Files preview process identity changed",
    )?;
    task.send(libc::SIGKILL)?;
    t.wait_state("files", "preview provider exit", |v| {
        v["result"]["error"].as_str().is_some_and(|s| !s.is_empty())
            || v["result"].as_object().is_some_and(|o| o.is_empty())
    })?;
    ensure(
        t.state("files")?["ready"] == true,
        "Preview crash stopped directory backend",
    )?;
    Ok(())
}

pub(super) fn restart(
    t: &mut Test,
    target: &std::path::Path,
    files_resource: &std::path::Path,
    fresh_resource: &std::path::Path,
) -> Result<()> {
    t.call("restartFilesPreview", &[&s(target)])?;
    t.wait_state("files", "Files preview restart", |v| {
        v["result"]["type"] == "image"
    })?;
    t.call("release", &["files"])?;
    t.wait_state("files", "Files recovered image", |v| v["imageStatus"] == 1)?;
    wait("orphaned resource cleanup", 20, || {
        Ok((!files_resource.exists()).then_some(()))
    })?;
    ensure(
        fresh_resource.exists(),
        "New Files provider removed live utility resource",
    )?;
    t.check("Preview crash leaves directory backend usable and reconnect cleans only dead-owner resources");
    Ok(())
}
