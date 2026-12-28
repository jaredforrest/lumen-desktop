use super::*;
pub(super) fn loss(t: &mut Test) -> Result<Value> {
    t.query("neighbor")?;
    t.settled("neighbor")?;
    let neighbor_token = t.rows()?[0]["token"].clone();
    t.marker("hold-search-neighbor ")?;
    t.query("neighbor ")?;
    wait("pending neighbor query", 12, || {
        Ok(t.response("neighbor ")?.then_some(()))
    })?;
    stop_provider(t)?;
    verify_no_cached_action(t)?;
    Ok(neighbor_token)
}

fn stop_provider(t: &mut Test) -> Result<()> {
    unsafe { libc::kill(t.provider_pid()?, libc::SIGTERM) };
    wait("provider exit", 12, || {
        Ok((t.state()?["available"] == false).then_some(()))
    })?;
    Ok(())
}

fn verify_no_cached_action(t: &mut Test) -> Result<()> {
    ensure(
        t.rows()?.is_empty() && t.state()?["error"].as_str().is_some_and(|s| !s.is_empty()),
        "Provider loss retained actions",
    )?;
    t.key(&["-k", "Return"])?;
    ensure(t.opened()?.len() == 2, "Provider loss opened cached action")?;
    t.check("provider loss clears cached action and prevents launch");
    Ok(())
}
pub(super) fn restart(t: &mut Test, neighbor_token: Value) -> Result<()> {
    t.unmarker("hold-search-neighbor ")?;
    wait("provider reconnect", 12, || {
        let st = t.state()?;
        Ok((st["available"] == true
            && st["searching"] == false
            && st["results"].as_array().is_some_and(|a| !a.is_empty()))
        .then_some(()))
    })?;
    ensure(
        t.rows()?[0]["path"] == s(&t.docs.join("neighbor four.txt"))
            && t.rows()?[0]["token"] != neighbor_token,
        "Provider reconnect not scoped",
    )?;
    t.check("provider restart recovers scoped results");
    Ok(())
}
pub(super) fn removed(t: &mut Test) -> Result<()> {
    t.query("ext:txt")?;
    t.settled("ext:txt")?;
    t.key(&["-k", "Down"])?;
    wait("physical search Down selects second result", 12, || {
        Ok((t.state()?["selected"] == 1).then_some(()))
    })?;
    let selected = t.selected()?["path"]
        .as_str()
        .ok_or("selected path")?
        .to_owned();
    fs::remove_file(&selected)?;
    wait("removed selected result", 12, || {
        Ok(t.rows()?
            .iter()
            .all(|r| r["path"] != selected)
            .then_some(()))
    })?;
    ensure(
        t.state()?["selected"] == -1,
        "Removed row retargeted selection",
    )?;
    t.key(&["-k", "Return"])?;
    pause(150);
    ensure(t.opened()?.len() == 2, "Removed row opened adjacent result")?;
    t.check("removed selected row never retargets adjacent result");
    Ok(())
}
pub(super) fn stale(t: &mut Test) -> Result<()> {
    let before = t.logs()?.len();
    t.marker("hold-search-alpha")?;
    t.query("alpha")?;
    wait("category pending query", 12, || {
        Ok(t.logs()?
            .iter()
            .skip(before)
            .any(|r| r["kind"] == "request" && r["data"]["query"] == "alpha")
            .then_some(()))
    })?;
    t.pointer("Applications")?;
    wait("changed category", 12, || {
        Ok((t.state()?["provider"] == "Applications").then_some(()))
    })?;
    t.unmarker("hold-search-alpha")?;
    pause(200);
    ensure(
        t.rows()?.is_empty(),
        "Late file rows leaked into Applications",
    )?;
    t.check("late file results do not leak into another category");
    Ok(())
}
pub(super) fn categories(t: &mut Test) -> Result<()> {
    t.pointer("Applications")?;
    wait("Applications category", 12, || {
        Ok((t.state()?["provider"] == "Applications").then_some(()))
    })?;
    ensure(t.rows()?.is_empty(), "Unexpected application rows")?;
    t.pointer("Actions")?;
    wait("Actions category", 12, || {
        Ok((t.state()?["provider"] == "Actions").then_some(()))
    })?;
    t.query("Control")?;
    wait("action category", 12, || {
        Ok(t.rows()?
            .iter()
            .any(|r| r["kind"] == "action")
            .then_some(()))
    })?;
    ensure(
        t.rows()?.iter().all(|r| r["kind"] == "action"),
        "Category provenance changed",
    )?;
    t.check("category transitions preserve provenance");
    Ok(())
}
