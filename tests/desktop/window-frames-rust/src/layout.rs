use super::*;

pub(super) fn launch(f: &mut Fixture) -> Result<(PathBuf, usize)> {
    let menu = f.out.join("layout-menu-fixture.qml");
    let assets = fs::canonicalize(&f.assets)?;
    fs::write(
        &menu,
        format!(
            "import QtQuick\nimport Quickshell\nimport Quickshell.Io\nimport \"file:{}\" as D\nShellRoot {{\n QtObject \
                {{id:stub;property string popupOwner:\"\";signal dismissPopups(string owner);function \
                claimPopup(owner){{popupOwner=owner;dismissPopups(owner);}}}}\n D.WindowLayoutMenu \
                {{id:menu;shell:stub}}\n IpcHandler {{target:\"fixture\";function status():string{{return \
                JSON.stringify({{visible:menu.visible,target:menu.target,supported:menu.supported}});}}}}\n}}\n",
            assets.display()
        ),
    )?;
    let menu_id = f.launch("quickshell", &["-p", &s(&menu)], "layout-menu.log", false)?;
    wait("layout menu supported", || {
        Ok(truth(&f.menu_status(&menu)?, "supported").then_some(()))
    })?;
    Ok((menu, menu_id))
}

pub(super) fn hover(f: &mut Fixture, pointer: usize, menu: &std::path::Path) -> Result<()> {
    f.ipc("seat seat0 cursor set 200 100")?;
    f.children.write(pointer, "m -140 -84\n")?;
    wait("green hover menu", || {
        Ok(truth(&f.menu_status(menu)?, "visible").then_some(()))
    })?;
    nap(700);
    ensure(
        truth(&f.menu_status(menu)?, "visible"),
        "Hover menu closed on green",
    )?;
    f.children.write(pointer, "m 30 54\n")?;
    nap(500);
    ensure(
        truth(&f.menu_status(menu)?, "visible"),
        "Hover menu closed across gap",
    )?;
    f.grim("layout-menu.png")?;
    Ok(())
}

pub(super) fn fill(
    f: &mut Fixture,
    pointer: usize,
    menu: &std::path::Path,
    menu_id: usize,
) -> Result<()> {
    f.children.write(pointer, "p\nr\n")?;
    wait("menu Fill", || {
        Ok(truth(&f.named("Frame Test")?["lumen_state"], "filled").then_some(()))
    })?;
    ensure(
        !truth(&f.menu_status(menu)?, "visible"),
        "Layout menu remained open",
    )?;
    f.ipc("[title=\"^Frame Test$\"] lumen_window restore")?;
    f.children.terminate(menu_id)?;
    println!(
        "PASS: real green menu stays open at trigger and across pointer gap; captured-window Fill commits."
    );
    Ok(())
}

pub(super) fn fill_button(f: &mut Fixture) -> Result<()> {
    f.click(60, 16)?;
    ensure(
        number(&f.named("Frame Test")?, "fullscreen_mode")? != 0,
        "Green button did not fullscreen",
    )?;
    Ok(())
}

pub(super) fn toggle(f: &mut Fixture, original: &Value) -> Result<()> {
    f.ipc("[title=\"^Frame Test$\"] lumen_window fullscreen")?;
    f.ipc("[title=\"^Frame Test$\"] lumen_window fill")?;
    let filled = f.named("Frame Test")?;
    ensure(
        number(&filled, "fullscreen_mode")? == 0
            && number(&filled["deco_rect"], "height")? == 32
            && filled["type"] == "floating_con",
        format!("Fill state: {filled}"),
    )?;
    f.ipc("[title=\"^Frame Test$\"] lumen_window fill")?;
    let restored = f.named("Frame Test")?;
    ensure(
        restored["type"] == original["type"] && restored["rect"] == original["rect"],
        "Fill did not restore original placement",
    )?;
    Ok(())
}

pub(super) fn minimize(f: &mut Fixture, original: &Value) -> Result<()> {
    f.click(40, 16)?;
    ensure(
        f.named("Frame Test")?["scratchpad_state"] != "none",
        "Yellow button did not minimize",
    )?;
    f.ipc("[title=\"^Frame Test$\"] scratchpad show")?;
    let restored = f.named("Frame Test")?;
    ensure(
        restored["type"] == original["type"] && restored["rect"] == original["rect"],
        "Minimize did not restore placement",
    )?;
    Ok(())
}

pub(super) fn close(f: &mut Fixture) -> Result<()> {
    let n = f.named("Frame Test")?;
    fs::write(
        f.out.join("restored.json"),
        serde_json::to_string_pretty(&n)?,
    )?;
    f.grim("restored.png")?;
    let r = &n["deco_rect"];
    f.click(number(r, "x")? + 20, number(r, "y")? + 16)?;
    wait("frame close", || {
        Ok(f.leaves()?
            .iter()
            .all(|n| n["name"] != "Frame Test")
            .then_some(()))
    })?;
    println!(
        "PASS: native title bar is 32px; close, minimise/restore placement fullscreen and reversible fill work."
    );
    Ok(())
}
