use super::*;
pub(super) fn initial(t: &mut Test) -> Result<()> {
    t.pointer("Files")?;
    wait("Files category", 12, || {
        Ok((t.state()?["provider"] == "Files").then_some(()))
    })?;
    ensure(t.rows()?.is_empty(), "File category should begin empty")?;
    t.check("empty file category");
    Ok(())
}
pub(super) fn late(t: &mut Test) -> Result<()> {
    t.marker("hold-search-alpha")?;
    t.query("alpha")?;
    wait("delayed first query", 12, || {
        Ok(t.response("alpha")?.then_some(()))
    })?;
    t.query("beta")?;
    t.settled("beta")?;
    ensure(
        t.rows()?
            .iter()
            .all(|r| r["title"].as_str().is_some_and(|s| s.contains("beta"))),
        "Beta rows changed",
    )?;
    t.unmarker("hold-search-alpha")?;
    pause(300);
    ensure(
        t.rows()?
            .iter()
            .all(|r| r["title"].as_str().is_some_and(|s| s.contains("beta"))),
        "Late alpha results replaced beta",
    )?;
    t.check("late old query cannot replace current results");
    Ok(())
}
pub(super) fn preview(t: &mut Test) -> Result<()> {
    t.key(&["-M", "ctrl", "-k", "space", "-m", "ctrl"])?;
    wait("preview", 12, || {
        Ok((t.state()?["preview"]["type"] == "text").then_some(()))
    })?;
    ensure(
        t.state()?["preview"]["text"] == "Preview beta two.txt" && t.opened()?.is_empty(),
        "Preview changed selection or opened file",
    )?;
    t.check("preview selected identity without opening");
    Ok(())
}
pub(super) fn slow(t: &mut Test) -> Result<()> {
    t.marker("hold-preview-alpha one.txt")?;
    t.query("alpha")?;
    t.settled("alpha")?;
    let alpha = s(&t.docs.join("alpha one.txt"));
    wait("delayed preview", 12, || {
        Ok(t.logs()?
            .iter()
            .any(|r| {
                r["kind"] == "request"
                    && r["data"]["action"] == "preview"
                    && r["data"]["path"] == alpha
            })
            .then_some(()))
    })?;
    Ok(())
}
pub(super) fn replace(t: &mut Test) -> Result<()> {
    t.query("beta")?;
    t.settled("beta")?;
    wait("new preview", 12, || {
        Ok((t.state()?["preview"]["text"] == "Preview beta two.txt").then_some(()))
    })?;
    t.unmarker("hold-preview-alpha one.txt")?;
    pause(250);
    ensure(
        t.state()?["preview"]["text"] == "Preview beta two.txt",
        "Late preview displaced beta",
    )?;
    t.check("late preview cannot replace newly selected resource");
    Ok(())
}
pub(super) fn open(t: &mut Test) -> Result<()> {
    t.key(&["-k", "Return"])?;
    wait("selected open", 12, || {
        Ok((t.opened()?.len() == 1).then_some(()))
    })?;
    ensure(
        t.opened()? == vec![json!([uri(&t.docs.join("beta two.txt"))])],
        "Structured beta launch mismatch",
    )?;
    t.check("exact selected structured launch");
    Ok(())
}
pub(super) fn quoted(t: &mut Test) -> Result<()> {
    t.reopen()?;
    t.pointer("Files")?;
    t.query("quoted")?;
    t.settled("quoted")?;
    t.key(&["-k", "Return"])?;
    wait("quoted open", 12, || {
        Ok((t.opened()?.len() == 2).then_some(()))
    })?;
    ensure(
        t.opened()?.last() == Some(&json!([uri(&t.docs.join("quoted ; café.txt"))])),
        "Quoted path changed",
    )?;
    t.check("non ASCII metacharacter path preserved");
    Ok(())
}
pub(super) fn retired(t: &mut Test) -> Result<()> {
    t.reopen()?;
    t.pointer("Files")?;
    t.query("retire")?;
    t.settled("retire")?;
    let retired = t.docs.join("retire three.txt");
    fs::rename(&retired, t.docs.join("old-retired"))?;
    fs::write(&retired, "Replacement must not open")?;
    t.key(&["-k", "Return"])?;
    wait("replacement rejected", 12, || {
        Ok((t.state()?["opening"] == false).then_some(()))
    })?;
    ensure(
        t.opened()?.len() == 2 && t.state()?["visible"] == true,
        "Replacement opened or launcher dismissed",
    )?;
    t.check("same path replacement rejected before external dispatch");
    Ok(())
}
