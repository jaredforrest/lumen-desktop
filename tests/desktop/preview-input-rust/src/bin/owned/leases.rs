use super::*;

pub(super) fn pin_image(
    t: &mut Test,
    large: &[(PathBuf, &'static str, [u8; 3])],
) -> Result<(Value, Value, PathBuf)> {
    let pinned = t.state("quick")?;
    let old = uri_path(pinned["result"]["uri"].as_str().ok_or("pinned image URI")?);
    let accepted = pinned["controller"]["accepted"]
        .as_array()
        .ok_or("accepted log")?
        .len();
    t.call("pinRetirement", &["quick"])?;
    t.call("startPreview", &["quick", &s(&large[0].0)])?;
    t.wait_state("quick", "held actual Image retirement", |v| {
        v["controller"]["resourceRetirement"] == true
    })?;
    pause(200);
    let held = t.state("quick")?;
    ensure(
        old.exists()
            && held["source"] == uri(&old)
            && held["controller"]["accepted"]
                .as_array()
                .is_some_and(|a| a.len() == accepted),
        "Image lease released before acknowledgement",
    )?;
    Ok((pinned, held, old))
}

pub(super) fn retire_image(
    t: &mut Test,
    large: &[(PathBuf, &'static str, [u8; 3])],
    pinned: &Value,
    old: &std::path::Path,
    held: &Value,
) -> Result<Value> {
    t.call("unpinRetirement", &["quick"])?;
    t.wait_state("quick", "retired Image replacement reply", |v| {
        v["result"]["sourcePath"] == s(&large[0].0)
    })?;
    wait("held Image lease released", 20, || {
        Ok((!old.exists()).then_some(()))
    })?;
    t.call("release", &["quick"])?;
    t.wait_state("quick", "replacement image decoded", |v| {
        v["imageStatus"] == 1
    })?;
    let image_retirement = json!({"before":pinned,"held":held,"after":t.state("quick")?,"retiredUri":s(old),
            "retiredFileExists":old.exists()});
    t.check("Held actual Image source keeps old URI pinned and blocks replacement allocation until acknowledged \
        retirement");
    Ok(image_retirement)
}

pub(super) fn play(t: &mut Test) -> Result<(Value, PathBuf)> {
    let playing_path = t.docs.join("playing.mkv");
    video(&t.f, &playing_path, "red", 12)?;
    t.call("startPreview", &["quick", &s(&playing_path)])?;
    t.wait_state("quick", "playing media response", |v| {
        v["result"]["type"] == "media"
    })?;
    t.call("release", &["quick"])?;
    t.wait_state("quick", "actual media decoder ready", |v| {
        v["duration"].as_i64().unwrap_or(0) > 10000
    })?;
    t.call("play", &[])?;
    let playing = t.wait_state("quick", "actual MediaPlayer playback", |v| {
        v["playing"] == true
    })?;
    let old_media = uri_path(playing["result"]["uri"].as_str().ok_or("media URI")?);
    Ok((playing, old_media))
}

pub(super) fn pin_media(
    t: &mut Test,
    large: &[(PathBuf, &'static str, [u8; 3])],
    playing: &Value,
    old_media: &std::path::Path,
) -> Result<Value> {
    let accepted = playing["controller"]["accepted"]
        .as_array()
        .ok_or("accepted log")?
        .len();
    t.call("pinRetirement", &["quick"])?;
    t.call("startPreview", &["quick", &s(&large[1].0)])?;
    t.wait_state("quick", "held actual MediaPlayer retirement", |v| {
        v["controller"]["resourceRetirement"] == true
    })?;
    pause(200);
    let held = t.state("quick")?;
    ensure(
        old_media.exists()
            && held["source"] == uri(old_media)
            && held["controller"]["accepted"]
                .as_array()
                .is_some_and(|a| a.len() == accepted),
        "Playing media lease released early",
    )?;
    Ok(held)
}

pub(super) fn retire_media(
    t: &mut Test,
    out: &std::path::Path,
    large: &[(PathBuf, &'static str, [u8; 3])],
    held: &Value,
    image_retirement: &Value,
    playing: &Value,
    old_media: &std::path::Path,
) -> Result<()> {
    t.call("unpinRetirement", &["quick"])?;
    t.wait_state("quick", "retired media replacement reply", |v| {
        v["result"]["sourcePath"] == s(&large[1].0)
    })?;
    t.wait_state(
        "quick",
        "held MediaPlayer stopped and lease released",
        |v| !old_media.exists() && v["stopped"] == true,
    )?;
    let media_retirement = json!({"before":playing,"held":held,"after":t.state("quick")?,"retiredUri":s(old_media),
            "retiredFileExists":old_media.exists()});
    fs::write(
        out.join("retirement-leases.json"),
        serde_json::to_vec_pretty(&json!({"image":image_retirement,"media":media_retirement}))?,
    )?;
    t.check("Actual playing MediaPlayer source is retained until source-cleared and stopped acknowledgement before \
        replacement");
    Ok(())
}

pub(super) fn report(t: &mut Test, out: &std::path::Path) -> Result<()> {
    let log = fs::read_to_string(out.join("shell.log"))?;
    for marker in [
        "ReferenceError:",
        "TypeError:",
        "Binding loop",
        "Failed to load configuration",
        "Cannot assign",
    ] {
        ensure(!log.contains(marker), format!("QML error: {marker}"))?
    }
    ensure(t.checks.len() == 13, "Owned preview check count changed")?;
    fs::write(
        out.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"checks":t.checks,"resources":t.results,"final":t.state("quick")?}),
        )?,
    )?;
    Ok(())
}
