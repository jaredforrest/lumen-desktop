use super::*;

pub(super) fn window(fixture: &Fixture, children: &mut Children) -> Result<()> {
    children.launch(
        "quickshell",
        &["-p", fixture.qml.to_str().ok_or("QML path invalid")?],
        &fixture.envs,
        &fixture.out.join("shell.log"),
        false,
    )?;
    wait("Files ready", || {
        Ok((fixture.state()?["ready"] == true).then_some(()))
    })?;
    let native = wait("Files window", || fixture.window())?;
    call(
        "swaymsg",
        &[&format!(
            "[con_id={}] focus",
            native["id"].as_u64().ok_or("Native ID missing")?
        )],
        &fixture.envs,
    )?;
    Ok(())
}

pub(super) fn input(
    options: &Options,
    fixture: &Fixture,
    children: &mut Children,
) -> Result<usize> {
    children.launch(
        "wtype",
        &["-s", "60000"],
        &fixture.envs,
        &fixture.out.join("keyboard.log"),
        false,
    )?;
    let pointer = children.launch(
        options.pointer.to_str().ok_or("Pointer path invalid")?,
        &["pointer", "move", "0", "0"],
        &fixture.envs,
        &fixture.out.join("pointer.log"),
        true,
    )?;
    Ok(pointer)
}
