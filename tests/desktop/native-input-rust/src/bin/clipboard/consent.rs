use super::*;

pub(super) fn initial(c: &mut Fixture) -> Result<()> {
    ensure(
        c.state()?["enabled"] == false && empty(c)?,
        "Fresh home retained clipboard history",
    )?;
    c.producer("Synthetic before consent", None, 0)?;
    wait("ordinary clipboard pre-consent", 12, || {
        Ok((c.paste()? == "Synthetic before consent").then_some(()))
    })?;
    Ok(())
}

pub(super) fn decline(c: &mut Fixture) -> Result<()> {
    c.focus("Clipboard Launcher Fixture")?;
    c.ipc("open", &[])?;
    pause(150);
    c.f.call("wtype", &["-k", "Escape"])?;
    wait("consent decline", 12, || {
        Ok((c.state()?["visible"] == false).then_some(()))
    })?;
    ensure(
        c.history()?["enabled"] == false && empty(c)? && c.paste()? == "Synthetic before consent",
        "Declining consent changed ordinary clipboard",
    )?;
    Ok(())
}

pub(super) fn reopen(c: &mut Fixture) -> Result<()> {
    c.ipc("open", &[])?;
    wait("launcher reopen", 12, || {
        Ok((c.state()?["visible"] == true).then_some(()))
    })?;
    c.focus("Clipboard Launcher Fixture")?;
    c.pointer("Applications")?;
    wait("Applications provider", 12, || {
        Ok((c.state()?["provider"] == "Applications").then_some(()))
    })?;
    c.pointer("Clipboard")?;
    wait("Clipboard provider", 12, || {
        Ok((c.state()?["provider"] == "Clipboard").then_some(()))
    })?;
    Ok(())
}

pub(super) fn enable(c: &mut Fixture) -> Result<()> {
    c.pointer("Enable Clipboard History")?;
    wait("history enabled", 12, || {
        let v = c.state()?;
        Ok((v["enabled"] == true && v["busy"] == false).then_some(()))
    })?;
    wait("watcher ready", 12, || {
        Ok((fs::read_to_string(c.f.out.join("watcher.log"))?.contains("watching")).then_some(()))
    })?;
    ensure(empty(c)?, "Initial pre-consent offer was imported")?;
    Ok(())
}

pub(super) fn select_entry(c: &mut Fixture) -> Result<String> {
    c.producer("Synthetic alpha", None, 0)?;
    wait("alpha history", 12, || {
        Ok(has(c, "Synthetic alpha")?.then_some(()))
    })?;
    c.producer("Synthetic beta", None, 0)?;
    wait("beta history", 12, || {
        Ok(has(c, "Synthetic beta")?.then_some(()))
    })?;
    c.refresh("")?;
    let state = c.state()?;
    let alpha = state["results"]
        .as_array()
        .and_then(|rows| rows.iter().find(|v| v["title"] == "Synthetic alpha"))
        .ok_or("Alpha launcher result missing")?;
    let alpha_id = alpha["id"].as_str().ok_or("Alpha id missing")?.to_owned();
    c.ipc("select", &[&alpha_id])?;
    c.f.call("wtype", &["-k", "Return"])?;
    wait("history selection", 12, || {
        Ok(c.state()?["message"]
            .as_str()
            .unwrap_or("")
            .contains("Paste")
            .then_some(()))
    })?;
    Ok(alpha_id)
}

pub(super) fn paste(c: &mut Fixture) -> Result<()> {
    ensure(
        c.paste()? == "Synthetic alpha" && c.state()?["document"] == "",
        "History selection inserted into document or copied wrong text",
    )?;
    c.ipc("documentFocus", &[])?;
    pause(200);
    c.focus("Clipboard Document Observer")?;
    c.f.call("wtype", &["-M", "ctrl", "v", "-m", "ctrl"])?;
    wait("explicit document paste", 12, || {
        Ok((c.state()?["document"] == "Synthetic alpha").then_some(()))
    })?;
    c.ipc("open", &[])?;
    wait("launcher return", 12, || {
        Ok((c.state()?["visible"] == true).then_some(()))
    })?;
    c.refresh("")?;
    Ok(())
}
