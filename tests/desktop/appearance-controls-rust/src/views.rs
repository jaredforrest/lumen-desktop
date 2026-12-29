use super::*;

pub(super) fn help(fixture: &Fixture) -> Result<()> {
    fixture.ipc(&["helpShow"])?;
    pause(300);
    fixture.call("swaymsg", &["[title=\"Desktop Help\"]", "focus"])?;
    fixture.key(&["-s", "400", "remote keyboard"])?;
    wait("Help search", || Ok(fixture.state()?["helpMatches"] == 1))?;
    fixture.screenshot("help-search.png")?;
    fixture.ipc(&["helpClose"])?;
    Ok(())
}

pub(super) fn stack(docs: &std::path::Path, fixture: &Fixture) -> Result<()> {
    fixture.ipc(&["stackShow", docs.to_str().ok_or("Non-UTF8 docs")?])?;
    wait("Downloads stack", || {
        Ok(fixture.state()?["stackTotal"] == 20)
    })?;
    require(fixture.state()?["stackRows"] == 20, "Downloads rows")?;
    fixture.screenshot("downloads-stack.png")?;
    fixture.ipc(&["stackClose"])?;
    pause(1700);
    require(
        fixture.state()?["scrollOpacity"].as_f64() == Some(0.0),
        "Scrollbar idle hide",
    )?;
    fixture.screenshot("light.png")?;
    Ok(())
}

pub(super) fn preview(docs: &std::path::Path, fixture: &Fixture) -> Result<()> {
    let example = docs.join("example.png");
    make_png(&example)?;
    require(
        fixture.ipc(&["mediaCheck"])?.starts_with("PASS"),
        "Media source/seek isolation",
    )?;
    fixture.screenshot("media-expanded.png")?;
    fixture.ipc(&["mediaClose"])?;
    fixture.ipc(&["previewShow", example.to_str().ok_or("Non-UTF8 example")?])?;
    pause(700);
    fixture.screenshot("quick-look.png")?;
    fixture.ipc(&["previewSave", example.to_str().ok_or("Non-UTF8 example")?])?;
    pause(600);
    fixture.screenshot("save-dialog.png")?;
    fixture.key(&["-k", "Escape"])?;
    fixture.ipc(&["previewClose"])?;
    Ok(())
}

pub(super) fn info(fixture: &Fixture) -> Result<()> {
    fixture.ipc(&["remoteShow"])?;
    pause(300);
    fixture.call("swaymsg", &["[title=\"Remote Desktop\"]", "focus"])?;
    fixture.focus_key("remoteSelect", &["-k", "Right"])?;
    require(
        fixture.state()?["remoteSelection"] == "vnc",
        "Remote keyboard selection",
    )?;
    fixture.screenshot("remote-desktop.png")?;
    fixture.ipc(&["remoteClose"])?;
    fixture.ipc(&["infoShow"])?;
    pause(300);
    fixture.screenshot("file-info.png")?;
    fixture.ipc(&["infoClose"])?;
    Ok(())
}

pub(super) fn theme(fixture: &Fixture) -> Result<()> {
    for dark in [false, true] {
        fixture.ipc(&["theme", if dark { "true" } else { "false" }])?;
        for page in ["Fonts", "Colours", "Spelling", "Shortcuts"] {
            fixture.ipc(&["toolShow", page])?;
            pause(350);
            fixture.screenshot(&format!(
                "{}-{}.png",
                if dark { "dark" } else { "light" },
                page.to_lowercase()
            ))?;
            fixture.ipc(&["toolClose"])?;
        }
        fixture.ipc(&["displayShow"])?;
        pause(300);
        fixture.screenshot(&format!(
            "{}-displays.png",
            if dark { "dark" } else { "light" }
        ))?;
        fixture.ipc(&["displayClose"])?;
    }
    Ok(())
}

pub(super) fn scale(fixture: &Fixture) -> Result<()> {
    for scale in ["1.5", "2"] {
        fixture.call(
            "swaymsg",
            &[
                "output",
                "HEADLESS-1",
                "resolution",
                "1920x1080",
                "scale",
                scale,
            ],
        )?;
        fixture.ipc(&["toolShow", "Colours"])?;
        pause(400);
        fixture.screenshot(&format!("colours-scale-{scale}.png"))?;
        fixture.ipc(&["toolClose"])?;
    }
    Ok(())
}

pub(super) fn report(fixture: &Fixture) -> Result<()> {
    let checks = [
        "media source selection, bounded seek and capability checks",
        "destructive button keyboard activation",
        "combo keyboard selection commits highlighted row",
        "colour RGB and alpha round trip",
        "automatic scrollbar idle hide",
        "session cancellation and explicit confirmation with execution disabled",
        "Help search via real keyboard",
        "Downloads preview reports all twenty files",
        "isolated preview, inspector, utilities and display fixtures in light/dark with 150/200 percent captures",
    ];
    fs::write(
        fixture.options.output.join("result.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(&json!({"passed":true,"checks":checks}))?
        ),
    )?;
    let logs = fs::read_to_string(fixture.options.output.join("ui.log"))?;
    require(
        ![
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Unable to assign",
            "Cannot assign [undefined]",
        ]
        .iter()
        .any(|marker| logs.contains(marker)),
        "Appearance UI emitted QML errors",
    )?;
    Ok(())
}
