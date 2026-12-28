use super::*;
fn traverse(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.open_menu("Desktop", "menu-bystander")?;
    for (keys, index) in [
        (vec!["-k", "Home"], 0),
        (vec!["-k", "Tab"], 1),
        (vec!["-k", "Tab"], 3),
        (vec!["-k", "ISO_Left_Tab"], 1),
    ] {
        f.key(&keys)?;
        require(
            f.state()?["layout"]["selectedIndex"] == index,
            format!("Wrong keyboard selection after {keys:?}"),
        )?;
    }
    f.key(&["-k", "End"])?;
    f.key(&["-k", "Up"])?;
    let logout = wait("session stub row", || f.named("Log Out…"))?;
    require(
        logout.role == "menu item" && f.action(&logout.reference)?,
        "Session semantic action failed",
    )?;
    wait_true("session fixture action once", || {
        Ok(f.state()?["sessions"] == json!(["logout"]))
    })?;
    checks.push("Home End Tab Backtab and arrows skip separators; session action reaches fixture stub exactly once");

    Ok(())
}
fn activate(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    f.open_menu("Desktop", "menu-bystander")?;
    let logout = wait("physical session stub row", || f.named("Log Out…"))?;
    f.point(&logout.reference)?;
    f.pointer_command("p")?;
    f.pointer_command("r")?;
    wait_true("pointer session stub once", || {
        Ok(f.state()?["sessions"] == json!(["logout"]))
    })?;
    let _ = f.action(&logout.reference);
    require(
        f.state()?["sessions"] == json!(["logout"]),
        "Destroyed session reference repeated action",
    )?;
    checks.push("Physical session activation dispatches once and closed/destroyed menu references cannot repeat it");

    Ok(())
}
pub(super) fn run(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    traverse(f, checks)?;
    activate(f, checks)?;
    Ok(())
}
