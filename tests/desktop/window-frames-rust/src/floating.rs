use super::*;

pub(super) fn launch(f: &mut Fixture, sleeper: &str) -> Result<()> {
    f.launch(
        "foot",
        &["--title=Floating Frame Test", sleeper, "--sleep"],
        "floating-foot.log",
        false,
    )?;
    f.wait_named("Floating Frame Test")?;
    f.ipc("[title=\"^Floating Frame Test$\"] floating enable, resize set width 500 px height 320 px, move position 150 \
        px 170 px")?;
    wait("floating placement", || {
        Ok(f.leaves()?.into_iter().find(|n| {
            n["name"] == "Floating Frame Test"
                && n["type"] == "floating_con"
                && number(&n["rect"], "width").unwrap_or(1000) < 600
                && number(&n["rect"], "height").unwrap_or(1000) < 450
        }))
    })?;
    Ok(())
}

pub(super) fn restore(f: &mut Fixture) -> Result<Value> {
    let before = f.named("Floating Frame Test")?;
    f.ipc("[title=\"^Floating Frame Test$\"] lumen_window minimize")?;
    f.ipc("workspace 2")?;
    f.ipc("[title=\"^Floating Frame Test$\"] scratchpad show")?;
    let after = f.named("Floating Frame Test")?;
    ensure(
        after["type"] == before["type"] && after["rect"] == before["rect"],
        "Floating minimize did not restore geometry",
    )?;
    Ok(before)
}

pub(super) fn fill(f: &mut Fixture, before: &Value) -> Result<()> {
    f.ipc("[title=\"^Floating Frame Test$\"] lumen_window fill")?;
    ensure(
        number(&f.named("Floating Frame Test")?["deco_rect"], "height")? == 32,
        "Floating Fill lost native frame",
    )?;
    f.ipc("[title=\"^Floating Frame Test$\"] lumen_window fill")?;
    ensure(
        f.named("Floating Frame Test")?["rect"] == before["rect"],
        "Floating Fill did not restore geometry",
    )?;
    f.ipc("[title=\"^Floating Frame Test$\"] lumen_window minimize")?;
    Ok(())
}

pub(super) fn bounds(f: &mut Fixture) -> Result<()> {
    f.ipc("output HEADLESS-1 resolution 640x480 scale 1")?;
    f.ipc("[title=\"^Floating Frame Test$\"] scratchpad show")?;
    let limited = f.named("Floating Frame Test")?["rect"].clone();
    let x = number(&limited, "x")?;
    let y = number(&limited, "y")?;
    let w = number(&limited, "width")?;
    let h = number(&limited, "height")?;
    ensure(
        x >= 0 && y >= 0 && x + w <= 640 && y + h <= 480,
        format!("Floating restore outside small work area: {limited}"),
    )?;
    f.ipc("output HEADLESS-1 resolution 1280x900 scale 1")?;
    println!("PASS: restore constrains floating placement to a resized surviving work area.");
    Ok(())
}

pub(super) fn close(f: &mut Fixture) -> Result<()> {
    f.ipc("[title=\"^Floating Frame Test$\"] lumen_window close")?;
    wait("floating close", || {
        Ok(f.leaves()?.is_empty().then_some(()))
    })?;
    println!("PASS: floating minimize/fill restore geometry after a workspace change.");
    Ok(())
}
