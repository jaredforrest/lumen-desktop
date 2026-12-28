use super::*;

pub(super) fn open(t: &mut Test, one: &std::path::Path) -> Result<()> {
    t.show(one)?;
    t.click("quick", "Open")?;
    wait("captured Open", 12, || {
        Ok((t.records("opened.jsonl")?.len() == 1).then_some(()))
    })?;
    ensure(
        t.records("opened.jsonl")?[0] == json!([uri(one)]),
        "Quick Look Open URI changed",
    )?;
    t.check("Actual Quick Look Open dispatches exact captured source through private observer");
    Ok(())
}

pub(super) fn reject_replaced(
    t: &mut Test,
    one: &std::path::Path,
    docs: &std::path::Path,
) -> Result<PathBuf> {
    let before = t.state()?["result"].clone();
    let replacement = docs.join("replacement.png");
    image(&replacement, [0, 255, 0])?;
    fs::rename(&replacement, one)?;
    t.click("quick", "Open")?;
    wait("replacement refused", 12, || {
        Ok((t.state()?["message"] == "The selected file changed").then_some(()))
    })?;
    ensure(
        t.records("opened.jsonl")?.len() == 1
            && t.state()?["result"]["actionCapability"] == before["actionCapability"],
        "Replacement dispatched or altered preview",
    )?;
    t.check(
        "Original replacement produces zero dispatch and preserves successful immutable preview",
    );
    Ok(replacement)
}

pub(super) fn held_pointer(
    t: &mut Test,
    one: &std::path::Path,
    two: &std::path::Path,
) -> Result<()> {
    t.show(one)?;
    t.press("quick", "Open")?;
    t.show(two)?;
    t.release()?;
    pause(150);
    ensure(
        t.records("opened.jsonl")?.len() == 1,
        "Held Open retargeted",
    )?;
    t.check("Held pointer Open cannot retarget a newly selected preview");
    Ok(())
}

pub(super) fn open_with(t: &mut Test, two: &std::path::Path) -> Result<()> {
    t.menu("Open With…")?;
    t.click("quick", "Private Preview Observer")?;
    wait("Open With observer", 12, || {
        Ok((t.records("opened.jsonl")?.len() == 2).then_some(()))
    })?;
    let opened = t.records("opened.jsonl")?;
    ensure(
        opened
            .last()
            .and_then(|v| v[0].as_str())
            .is_some_and(|v| v == s(two) || v == uri(two)),
        "Open With target changed",
    )?;
    t.check("Actual Quick Look Open With chooses registered private application");
    Ok(())
}

pub(super) fn stale_chooser(
    t: &mut Test,
    two: &std::path::Path,
    replacement: &std::path::Path,
) -> Result<()> {
    t.menu("Open With…")?;
    wait("chooser visible", 12, || {
        Ok(t.button("quick", "Private Preview Observer")?["title"]
            .as_str()
            .map(str::to_owned))
    })?;
    image(replacement, [255, 255, 0])?;
    fs::rename(replacement, two)?;
    t.click("quick", "Private Preview Observer")?;
    wait("stale chooser refused", 12, || {
        Ok((t.state()?["message"] == "The selected file changed").then_some(()))
    })?;
    ensure(
        t.records("opened.jsonl")?.len() == 2,
        "Stale chooser dispatched",
    )?;
    t.check("Stale application chooser cannot dispatch replacement resource");
    Ok(())
}
