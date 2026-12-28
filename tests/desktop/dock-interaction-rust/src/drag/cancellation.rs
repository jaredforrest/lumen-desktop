use super::*;
pub(super) fn required(f: &mut Fixture, position: &mut Position) -> Result<()> {
    press(f, position, "files")?;
    let (x, y) = center(f, "b")?;
    f.move_to(position, x, y)?;
    button(f, "r")?;
    require(
        f.state()?["activations"] == json!([]),
        "Required Dock item activated a bystander",
    )?;
    Ok(())
}
pub(super) fn escape(f: &mut Fixture, position: &mut Position) -> Result<()> {
    let count = writes(f)?;
    press(f, position, "a")?;
    let (x, y) = center(f, "b")?;
    f.move_to(position, x, y)?;
    wait_true("Held Dock drag", || Ok(f.state()?["dragging"] == true))?;
    f.call("wtype", &["-k", "Escape"])?;
    outside(f, position)?;
    button(f, "r")?;
    require(
        writes(f)? == count && f.state()?["activations"] == json!([]),
        "Escape wrote Dock settings",
    )?;
    Ok(())
}
pub(super) fn cancel(f: &mut Fixture, position: &mut Position) -> Result<()> {
    for (action, args) in [
        ("busy", vec!["true"]),
        ("replace", vec![]),
        ("remove", vec![]),
    ] {
        reset(f)?;
        let count = writes(f)?;
        press(f, position, "a")?;
        let (x, y) = center(f, "b")?;
        f.move_to(position, x, y)?;
        wait_true("Captured Dock drag", || Ok(f.state()?["dragging"] == true))?;
        f.ipc(action, &args)?;
        outside(f, position)?;
        button(f, "r")?;
        require(
            writes(f)? == count && f.state()?["activations"] == json!([]),
            format!("{action} did not cancel captured pointer"),
        )?;
    }
    Ok(())
}
pub(super) fn remove(f: &mut Fixture, position: &mut Position) -> Result<()> {
    reset(f)?;
    let count = writes(f)?;
    press(f, position, "a")?;
    let (x, y) = center(f, "b")?;
    f.move_to(position, x, y)?;
    outside(f, position)?;
    f.screenshot("removal-cue.png")?;
    button(f, "r")?;
    removed(f, count)?;
    Ok(())
}
fn removed(f: &Fixture, count: usize) -> Result<()> {
    wait_true("Dock pin removed", || {
        Ok(writes(f)? == count + 1 && f.state()?["busy"] == false)
    })?;
    require(
        f.state()?["pins"] == json!(["fixture-b", "unknown-retained"])
            && !keys(&f.state()?).contains(&"a".to_owned()),
        "Wrong pin removed",
    )?;
    Ok(())
}
