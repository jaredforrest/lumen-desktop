use super::*;

pub(super) fn disable(c: &mut Fixture) -> Result<()> {
    c.pointer("Disable History")?;
    wait("disabled history", 12, || {
        let v = c.state()?;
        Ok((v["busy"] == false && v["enabled"] == false).then_some(()))
    })?;
    ensure(empty(c)?, "Disable retained history")?;
    c.producer("Synthetic after disable", None, 0)?;
    pause(300);
    ensure(
        empty(c)? && c.paste()? == "Synthetic after disable",
        "Disable interrupted ordinary clipboard",
    )?;
    c.pointer("Enable Clipboard History")?;
    wait("reenabled history", 12, || {
        let v = c.state()?;
        Ok((v["enabled"] == true && v["busy"] == false).then_some(()))
    })?;
    Ok(())
}

pub(super) fn observer(c: &mut Fixture) -> Result<i32> {
    pause(150);
    c.producer("Synthetic before stop failure", None, 0)?;
    wait("pre-stop-failure offer", 12, || {
        Ok(has(c, "Synthetic before stop failure")?.then_some(()))
    })?;
    c.refresh("")?;
    let watcher = watcher_pid(c)?;
    let children = fs::read_to_string(format!("/proc/{watcher}/task/{watcher}/children"))?;
    let children = children.split_whitespace().collect::<Vec<_>>();
    ensure(
        children.len() == 1,
        format!("Watcher observer children: {children:?}"),
    )?;
    let observer_pid: i32 = children[0].parse()?;
    ensure(
        fs::canonicalize(format!("/proc/{observer_pid}/exe"))?
            == fs::canonicalize(&c.opt.observer)?,
        "Watcher child is not native observer",
    )?;
    Ok(observer_pid)
}

pub(super) fn stop_failure(c: &mut Fixture, observer_pid: i32) -> Result<PathBuf> {
    let failure = c.f.out.join("control-failure");
    fs::write(&failure, "stop")?;
    clear(c)?;
    wait("observer reaped after stop failure", 12, || {
        Ok((!PathBuf::from(format!("/proc/{observer_pid}")).exists()).then_some(()))
    })?;
    ensure(
        c.state()?["enabled"] == false
            && empty(c)?
            && c.paste()? == "Synthetic before stop failure",
        "Stop failure did not revoke consent or preserve ordinary clipboard",
    )?;
    fs::remove_file(&failure)?;
    c.pointer("Enable Clipboard History")?;
    wait("reenabled after stop failure", 12, || {
        let v = c.state()?;
        Ok((v["enabled"] == true && v["busy"] == false).then_some(()))
    })?;
    Ok(failure)
}

pub(super) fn start_failure(c: &mut Fixture, failure: &std::path::Path) -> Result<()> {
    pause(150);
    c.producer("Synthetic before start failure", None, 0)?;
    wait("pre-start-failure offer", 12, || {
        Ok(has(c, "Synthetic before start failure")?.then_some(()))
    })?;
    c.refresh("")?;
    fs::write(failure, "start")?;
    clear(c)?;
    ensure(
        c.state()?["enabled"] == false
            && empty(c)?
            && c.paste()? == "Synthetic before start failure",
        "Start failure left history or changed clipboard",
    )?;
    fs::remove_file(failure)?;
    Ok(())
}

pub(super) fn empty_provider(c: &mut Fixture) -> Result<(PathBuf, String)> {
    let empty_provider = c
        .opt
        .producer
        .parent()
        .ok_or("Producer has no parent")?
        .join("lumen-test-clipboard-empty-provider");
    c.f.launch(&s(&empty_provider), &[], "empty-provider.log", false)?;
    let empty_log = c.f.out.join("empty-provider.log");
    let unavailable = wait("empty provider display", 12, || {
        Ok(fs::read_to_string(&empty_log)
            .ok()
            .filter(|s| !s.trim().is_empty()))
    })?;
    let marker = c.f.out.join("empty-provider");
    Ok((marker, unavailable))
}

pub(super) fn unsupported(
    c: &mut Fixture,
    unavailable: &str,
    marker: &std::path::Path,
) -> Result<()> {
    fs::write(marker, unavailable.trim())?;
    c.pointer("Enable Clipboard History")?;
    wait("unsupported provider rejected", 12, || {
        let v = c.state()?;
        Ok((v["busy"] == false
            && v["enabled"] == false
            && v["error"].as_str().is_some_and(|s| !s.is_empty()))
        .then_some(()))
    })?;
    ensure(
        c.history()?["enabled"] == false && c.history()?["collecting"] == false,
        "Unsupported provider claimed collection",
    )?;
    Ok(())
}

pub(super) fn supported(c: &mut Fixture, marker: &std::path::Path) -> Result<()> {
    fs::remove_file(marker)?;
    c.pointer("Enable Clipboard History")?;
    wait("supported provider enabled", 12, || {
        let v = c.state()?;
        Ok((v["busy"] == false && v["enabled"] == true && v["collecting"] == true).then_some(()))
    })?;
    Ok(())
}

pub(super) fn transient(
    c: &mut Fixture,
    unavailable: &str,
    marker: &std::path::Path,
) -> Result<()> {
    c.stop()?;
    fs::write(marker, unavailable.trim())?;
    c.start()?;
    pause(200);
    c.refresh("")?;
    let state = c.state()?;
    ensure(
        state["enabled"] == true
            && state["collecting"] == false
            && state["error"]
                .as_str()
                .unwrap_or("")
                .to_lowercase()
                .contains("unavailable")
            && c.history()?["enabled"] == true
            && c.history()?["collecting"] == false,
        "Transient provider failure discarded consent or claimed collection",
    )?;
    Ok(())
}

pub(super) fn resume(c: &mut Fixture, marker: &std::path::Path) -> Result<()> {
    fs::remove_file(marker)?;
    c.stop()?;
    c.start()?;
    wait("watcher collecting after transient failure", 12, || {
        Ok((c.history()?["collecting"] == true).then_some(()))
    })?;
    Ok(())
}
