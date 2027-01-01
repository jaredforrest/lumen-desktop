use super::*;
pub(super) fn start(t: &mut Test) -> Result<()> {
    t.reopen()?;
    wait("fresh quota provider", 12, || {
        Ok(t.state()?["available"].as_bool().filter(|v| *v))
    })?;
    t.pointer("Files")?;
    for i in 1..=3 {
        fs::File::create(t.docs.join(format!("quota{i}.bin")))?.set_len(64 * 1024 * 1024)?
    }
    Ok(())
}
pub(super) fn working_set(t: &mut Test) -> Result<()> {
    let mut retired = Vec::<PathBuf>::new();
    let mut working = Vec::<Value>::new();
    for i in 1..=3 {
        select(t, i)?;
        let live = live_files(t)?;
        ensure(
            live.len() == 1 && fs::metadata(&live[0])?.len() == 64 * 1024 * 1024,
            "Snapshot working set exceeded 64 MiB",
        )?;
        ensure(
            retired.iter().all(|p| !p.exists()),
            "Retired snapshot still exists",
        )?;
        retired.extend(live.iter().cloned());
        working.push(json!({"selection":i,"bytes":64*1024*1024,"paths":live.iter().map(|p|s(p)).collect::<Vec<_>>() }));
    }
    fs::write(
        t.f.out.join("working-set.json"),
        serde_json::to_vec_pretty(&working)?,
    )?;
    ensure(
        t.state()?["visible"] == true,
        "Quota check dismissed launcher",
    )?;
    t.check("192 MiB of successive real input copies reuse a bounded64 MiB working set after exact retirement");
    Ok(())
}
pub(super) fn select(t: &mut Test, i: usize) -> Result<()> {
    let q = format!("quota{i}");
    t.query(&q)?;
    t.settled(&q)?;
    if t.state()?["previewOpen"] == false {
        t.key(&["-M", "ctrl", "-k", "space", "-m", "ctrl"])?
    }
    wait(&format!("accepted bounded working set {i}"), 12, || {
        Ok((t.state()?["preview"]["reason"] == "unsupported").then_some(()))
    })?;
    Ok(())
}
pub(super) fn live_files(t: &mut Test) -> Result<Vec<PathBuf>> {
    let pid = t.provider_pid()?;
    // SAFETY: getuid reads the real UID without pointers or input arguments.
    let uid = unsafe { libc::getuid() };
    let base =
        t.f.root
            .path()
            .join(format!("lumen-preview-snapshots-{uid}"));
    let mut live = Vec::<PathBuf>::new();
    if base.exists() {
        for entry in fs::read_dir(&base)? {
            let p = entry?.path();
            if p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(&format!("{pid}-")))
            {
                add_files(p, &mut live)?;
            }
        }
    }
    Ok(live)
}
pub(super) fn add_files(p: PathBuf, live: &mut Vec<PathBuf>) -> Result<()> {
    for child in fs::read_dir(p)? {
        let file = child?.path();
        if file.is_file() {
            live.push(file)
        }
    }
    Ok(())
}
pub(super) fn dismiss(t: &mut Test) -> Result<()> {
    let previous = t.provider_pid()?;
    t.key(&["-k", "Escape"])?;
    wait("quota dismissal", 12, || {
        Ok((t.state()?["visible"] == false).then_some(()))
    })?;
    t.reopen()?;
    wait("new quota provider", 12, || {
        Ok(
            (t.state()?["available"] == true && t.provider_pid().is_ok_and(|p| p != previous))
                .then_some(()),
        )
    })?;
    Ok(())
}
pub(super) fn reopen(t: &mut Test) -> Result<()> {
    t.pointer("Files")?;
    t.query("quota3")?;
    t.settled("quota3")?;
    t.key(&["-M", "ctrl", "-k", "space", "-m", "ctrl"])?;
    wait("quota reset after cached reopen", 12, || {
        Ok((t.state()?["preview"]["reason"] == "unsupported").then_some(()))
    })?;
    ensure(t.opened()?.len() == 4, "Quota reopen replayed launch")?;
    t.check("actual dismissal reopens cached index with fresh snapshot quota and no action replay");
    Ok(())
}
