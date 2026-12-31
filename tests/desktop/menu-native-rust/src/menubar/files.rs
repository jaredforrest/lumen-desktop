use super::*;
fn view(f: &mut Fixture) -> Result<()> {
    f.ipc("filesStart", &[])?;
    wait_true("first private Files", || {
        Ok(f.files_state()?["ready"] == true)
    })?;
    f.ipc("open", &["File"])?;
    f.ipc("open", &["View"])?;
    wait_true("Files menu context after heading change", || {
        Ok(f.files_state()?["focused"] == true)
    })?;
    let listing = wait("owned Files view command", || {
        Ok(f.named("as List")?.filter(|row| row.enabled))
    })?;
    require(
        f.action(&listing.reference)?,
        "Owned Files List action declined",
    )?;
    wait_true("owned Files list view", || {
        Ok(f.files_state()?["first"] == true)
    })?;
    Ok(())
}
fn second(f: &mut Fixture) -> Result<()> {
    f.ipc("filesSecond", &[])?;
    wait_true("second private Files", || {
        Ok(f.files_state()?["ready"] == true)
    })?;
    f.ipc("open", &["View"])?;
    let _icons = wait("captured second Files command", || {
        Ok(f.named("as Icons")?.filter(|row| row.enabled))
    })?;
    Ok(())
}
fn replace(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    let before = f.files_state()?;
    f.ipc("clear", &[])?;
    f.key(&["-k", "Home", "-k", "Down"])?;
    f.ipc("filesRetarget", &[])?;
    wait_true("changed Files target", || {
        Ok(f.files_state()?["same"] == false)
    })?;
    f.key(&["-k", "Return"])?;
    let after = f.files_state()?;
    require(
        after["first"] == before["first"]
            && after["second"] == before["second"]
            && f.state()?["fileActions"] == json!([]),
        "Changed Files target activated a view command",
    )?;
    f.key(&["-k", "Escape"])?;
    checks.push(
        "Owned Files legitimate view command works and a changed main-window context cancels captured menu input");

    Ok(())
}
fn unknown(f: &mut Fixture) -> Result<()> {
    f.ipc("settingsStart", &[])?;
    wait_true("actual Settings bystander", || {
        Ok(titled(&f.state()?, "System Settings"))
    })?;
    f.call("swaymsg", &["[title=\"System Settings\"]", "focus"])?;
    wait_true("Settings bridge context", || {
        Ok(f.state()?["bridge"]["title"] == "System Settings")
    })?;
    f.ipc("open", &["Application"])?;
    let unknown = wait("unknown owned close-all row", || {
        f.named("Close All Windows")
    })?;
    require(
        !unknown.enabled,
        "Unknown Settings grouping enabled Close All",
    )?;
    let _ = f.action(&unknown.reference);
    let files = f.files_state()?;
    require(
        files["settingsVisible"] == true
            && files["firstVisible"] == true
            && files["secondVisible"] == true,
        "Disabled Settings row closed a window",
    )?;
    f.key(&["-k", "Escape"])?;
    Ok(())
}
fn reassociate(f: &mut Fixture) -> Result<()> {
    f.ipc("filesFocusFirst", &[])?;
    wait_true("exact owned Files context", || {
        Ok(f.files_state()?["ready"] == true)
    })?;
    f.ipc("open", &["Application"])?;
    let close_all = wait("explicit owned close-all group", || {
        Ok(f.named("Close All Windows")?.filter(|row| row.enabled))
    })?;
    f.point(&close_all.reference)?;
    f.pointer_command("p")?;
    f.ipc("replaceAssociationEpoch", &[])?;
    f.pointer_command("r")?;
    let files = f.files_state()?;
    require(
        files["firstVisible"] == true
            && files["secondVisible"] == true
            && files["settingsVisible"] == true,
        "Old association epoch closed windows",
    )?;
    Ok(())
}
fn close_all(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    let close_all = wait("fresh owned group epoch", || {
        Ok(f.named("Close All Windows")?.filter(|row| row.enabled))
    })?;
    f.point(&close_all.reference)?;
    f.pointer_command("p")?;
    f.pointer_command("r")?;
    wait_true("captured Files group close", || {
        let files = f.files_state()?;
        Ok(files["firstVisible"] == false && files["secondVisible"] == false)
    })?;
    require(
        f.files_state()?["settingsVisible"] == true && titled(&f.state()?, "System Settings"),
        "Close All touched Settings",
    )?;
    checks.push("Explicit Files association scopes Close All, replacement association epoch cancels held input, \
        unknown Settings grouping stays disabled and Settings survives");

    Ok(())
}
fn dismiss(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.open_menu("Edit", "menu-bystander")?;
    f.key(&["-k", "Down", "-k", "Return"])?;
    require(
        f.state()?["layout"]["selectedIndex"] == -1,
        "Disabled Edit command selected",
    )?;
    f.key(&["-k", "Escape"])?;
    wait_true("disabled menu Escape", || Ok(f.state()?["menu"] == ""))?;
    require(
        f.state()?["focuses"] == json!([]),
        "Disabled Edit focused a window",
    )?;
    f.key(&["menu-focus-restored", "-k", "Return"])?;
    wait_true("physical ordinary client input after Escape", || {
        Ok(
            fs::read_to_string(f.options.output.join("menu-bystander-input.txt"))
                .is_ok_and(|text| text.contains("menu-focus-restored")),
        )
    })?;
    checks.push(
        "Disabled commands have no keyboard activation and Escape restores ordinary native focus",
    );
    Ok(())
}
pub(super) fn run(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    view(f)?;
    second(f)?;
    replace(f, checks)?;
    unknown(f)?;
    reassociate(f)?;
    close_all(f, checks)?;
    dismiss(f, checks)?;
    Ok(())
}
