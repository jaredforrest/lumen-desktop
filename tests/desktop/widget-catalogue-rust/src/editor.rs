use super::*;
pub(super) fn size(f: &mut Fixture) -> Result<String> {
    let identifier = item(&f.state()?)?["id"]
        .as_str()
        .ok_or("Widget id")?
        .to_owned();
    let (x, y) = local_point(f, &format!("widget-size-{identifier}"))?;
    f.click(x, y)?;
    f.key(&["-k", "Home", "-k", "Return"])?;
    wait_true("widget size", || {
        let value = f.state()?;
        Ok(item(&value)?["size"] == "small" && card(&value)?["width"] == 214)
    })?;
    let value = f.state()?;
    require(
        value["same"] == true && value["sameEditor"] == true,
        "Resize recreated widget",
    )?;
    Ok(identifier)
}
pub(super) fn remove(f: &mut Fixture, identifier: &str) -> Result<()> {
    let (x, y) = local_point(f, &format!("widget-remove-{identifier}"))?;
    f.click(x, y)?;
    wait_true("last widget removed", || {
        let value = f.state()?;
        Ok(value["preferences"]["desktopItems"] == json!([])
            && value["outputs"]
                .as_array()
                .is_some_and(|outputs| outputs.iter().all(|output| output["items"] == json!([]))))
    })?;
    Ok(())
}
pub(super) fn calendar(f: &mut Fixture, identifier: &str) -> Result<()> {
    let (x, y) = local_point(f, "widget-add-calendar")?;
    f.click(x, y)?;
    wait_true("calendar added", || {
        let value = f.state()?;
        Ok(item(&value)?["type"] == "calendar"
            && value["outputs"].as_array().is_some_and(|outputs| {
                outputs.iter().all(|output| {
                    output["items"]
                        .as_array()
                        .is_some_and(|items| items.len() == 1)
                })
            }))
    })?;
    require(
        item(&f.state()?)?["id"] != identifier,
        "Calendar reused identity",
    )?;
    Ok(())
}
pub(super) fn calendar_activation(f: &mut Fixture) -> Result<()> {
    f.screenshot(&format!("calendar-{}.png", f.options.theme))?;
    let (x, y) = widget_point(f, "calendar-open-related")?;
    f.click(x, y)?;
    wait_true("calendar pointer activation", || {
        Ok(f.state()?["activations"] == 1)
    })?;
    f.key(&["-k", "space"])?;
    wait_true("calendar keyboard activation", || {
        Ok(f.state()?["activations"] == 2)
    })?;
    pause(200);
    require(
        f.state()?["activations"] == 2,
        "Calendar activation duplicated",
    )?;
    Ok(())
}
pub(super) fn traversal(f: &mut Fixture) -> Result<()> {
    for _ in 0..3 {
        let (x, y) = local_point(f, "widget-add-clock")?;
        f.click(x, y)?;
    }
    let mut maximum = 0.0f64;
    for _ in 0..24 {
        f.key(&["-k", "Tab"])?;
        maximum = maximum.max(number(&f.state()?["scrollY"])?);
    }
    require(
        maximum > 0.0,
        "Keyboard traversal did not reveal editor controls",
    )?;
    Ok(())
}
pub(super) fn logs(f: &mut Fixture) -> Result<()> {
    require(f.state()?["error"] == "", "Widget state error")?;
    for name in ["shell.log", "shell-restart.log", "shell-crash-restart.log"] {
        let log = fs::read_to_string(f.options.output.join(name))?;
        require(
            ![
                "TypeError:",
                "ReferenceError:",
                "Binding loop",
                "Failed to load configuration",
                "Cannot assign",
            ]
            .iter()
            .any(|marker| log.contains(marker)),
            format!("{name} QML error"),
        )?;
    }
    Ok(())
}
