use super::*;
pub(super) fn hold(t: &mut Test) -> Result<i64> {
    t.pointer("Files")?;
    t.marker("hold-preview-picture.png")?;
    t.query("picture")?;
    t.settled("picture")?;
    if t.state()?["previewOpen"] == false {
        t.key(&["-M", "ctrl", "-k", "space", "-m", "ctrl"])?
    }
    wait("retained image response", 12, || {
        Ok(t.logs()?
            .iter()
            .any(|r| {
                r["kind"] == "response"
                    && r["data"]["action"] == "preview"
                    && r["data"]["name"] == "picture.png"
            })
            .then_some(()))
    })?;
    let held = t.state()?["previewId"].as_i64().ok_or("preview id")?;
    ensure(held > 0, "No held preview")?;
    Ok(held)
}
pub(super) fn refresh(t: &mut Test) -> Result<usize> {
    let before = t.logs()?.len();
    t.key(&["-M", "ctrl", "-k", "r", "-m", "ctrl"])?;
    let refresh = wait("identical selection refresh request", 12, || {
        Ok(t.logs()?
            .iter()
            .skip(before)
            .find(|r| {
                r["kind"] == "request"
                    && r["data"]["action"] == "search"
                    && r["data"]["query"] == "picture"
            })
            .and_then(|r| r["data"]["id"].as_i64()))
    })?;
    wait("identical selection refresh response", 12, || {
        Ok(t.logs()?
            .iter()
            .skip(before)
            .any(|r| r["kind"] == "response" && r["data"]["id"] == refresh)
            .then_some(()))
    })?;
    wait("identical selection refresh applied", 12, || {
        Ok((t.state()?["searching"] == false).then_some(()))
    })?;
    Ok(before)
}
pub(super) fn verify(t: &mut Test, held: i64, before: usize) -> Result<()> {
    ensure(
        t.state()?["previewId"] == held,
        "Same selection retired preview",
    )?;
    ensure(
        !t.logs()?.iter().skip(before).any(|r| {
            r["kind"] == "request"
                && r["data"]["action"] == "retire-preview"
                && r["data"]["requests"]
                    .as_array()
                    .is_some_and(|a| a.contains(&json!(held)))
        }),
        "Same selection sent retire-preview",
    )?;
    fs::write(
        t.f.out.join("same-selection-refresh.json"),
        serde_json::to_vec(
            &json!({"previewId":held,"selection":t.selected()?,"windowId":t.window}),
        )?,
    )?;
    Ok(())
}
pub(super) fn replace(t: &mut Test) -> Result<(Value, PathBuf)> {
    t.marker("hold-search-picture")?;
    let replacement = t.docs.join("replacement.png");
    png(&replacement, [0, 0, 255])?;
    fs::rename(&replacement, t.docs.join("picture.png"))?;
    t.unmarker("hold-preview-picture.png")?;
    let image = wait("actual image loaded", 12, || {
        let v: Value = serde_json::from_str(&t.ipc("image", &[])?)?;
        Ok((v["status"] == 1).then_some(v))
    })?;
    let source = image["source"].as_str().ok_or("image source")?;
    let snapshot = PathBuf::from(source.strip_prefix("file://").unwrap_or(source));
    Ok((image, snapshot))
}
pub(super) fn bytes(t: &mut Test, snapshot: &Path) -> Result<()> {
    let red = fs::read(&snapshot)?;
    let red_source = t.f.out.join("expected-red.png");
    png(&red_source, [255, 0, 0])?;
    let blue_source = t.f.out.join("expected-blue.png");
    png(&blue_source, [0, 0, 255])?;
    ensure(
        red == fs::read(&red_source)?
            && fs::read(t.docs.join("picture.png"))? == fs::read(&blue_source)?,
        "Retained image bytes changed",
    )?;
    Ok(())
}
pub(super) fn pixels(t: &mut Test, image: &Value, snapshot: &Path) -> Result<()> {
    let x = round(image["x"].as_f64().ok_or("image x")?);
    let y = round(image["y"].as_f64().ok_or("image y")?);
    let pixel = wait("retained pixels presented", 12, || {
        t.f.capture(&t.f.out.join("retained-image.png"), &["-o", "HEADLESS-1"])?;
        let v = t.f.call(
            "magick",
            &[
                &s(&t.f.out.join("retained-image.png")),
                "-format",
                &format!("%[pixel:p{{{x},{y}}}]"),
                "info:",
            ],
        )?;
        Ok(["srgb(255,0,0)", "srgba(255,0,0,1)"]
            .contains(&v.as_str())
            .then_some(v))
    })?;
    fs::write(
        t.f.out.join("retained-image-proof.json"),
        serde_json::to_vec(
            &json!({"image":image,"pixel":pixel,"retainedSha256":sha_file(&snapshot)?,
                    "replacementSha256":sha_file(&t.docs.join("picture.png"))?}),
        )?,
    )?;
    t.check("delayed image response loads retained original pixels after source replacement");
    Ok(())
}
