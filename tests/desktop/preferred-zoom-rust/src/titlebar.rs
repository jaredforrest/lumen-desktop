use super::*;

pub(super) fn double_click(f: &mut Fixture, mode: &str) -> Result<Value> {
    let original = f.reset()?;
    f.ipc(&format!("lumen_window titlebar-action {mode}"))?;
    let box_ = f.node()?;
    let deco = integer(&box_["deco_rect"]["height"])?;
    ensure(deco > 0, "Missing titlebar decoration")?;
    f.ipc(&format!(
        "seat seat0 cursor set {} {}",
        integer(&box_["rect"]["x"])? + 180,
        integer(&box_["rect"]["y"])? - deco / 2
    ))?;
    f.pointer_events(&["m 0 0", "p", "r", "p", "r"])?;
    Ok(original)
}

pub(super) fn zoom(f: &mut Fixture) -> Result<()> {
    wait("titlebar Zoom", || {
        let n = f.node()?;
        Ok((n["lumen_state"]["zoomed"] == true && Fixture::client(&n) == (640, 440)).then_some(()))
    })?;
    Ok(())
}

pub(super) fn fill(f: &mut Fixture) -> Result<()> {
    wait("titlebar Fill", || {
        let n = f.node()?;
        Ok(
            (n["lumen_state"]["filled"] == true && n["lumen_state"]["zoomed"] != true)
                .then_some(()),
        )
    })?;
    Ok(())
}

pub(super) fn minimize(f: &mut Fixture) -> Result<()> {
    wait("titlebar minimize", || {
        Ok((f.node()?["lumen_state"]["minimised"] == true).then_some(()))
    })?;
    f.ipc(&format!("{}scratchpad show", f.identity))?;
    wait("restore minimized subject", || {
        Ok((f.node()?["visible"] == true).then_some(()))
    })?;
    Ok(())
}

pub(super) fn actions(f: &mut Fixture) -> Result<()> {
    let pointer = f.opt.pointer.display().to_string();
    f.pointer_index = Some(f.launch(
        &pointer,
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?);
    for mode in ["none", "zoom", "fill", "minimize"] {
        let original = titlebar::double_click(f, mode)?;

        match mode {
            "none" => {
                thread::sleep(Duration::from_millis(300));
                ensure(
                    Fixture::saved(&f.node()?) == original,
                    "None titlebar action changed placement",
                )?
            }
            "zoom" => {
                titlebar::zoom(f)?;
            }
            "fill" => {
                titlebar::fill(f)?;
            }
            _ => {
                titlebar::minimize(f)?;
            }
        }
        f.record(
            json!({"case":format!("physical titlebar double-click {mode}"),"after":f.node()?}),
        );
        thread::sleep(Duration::from_millis(350));
    }
    Ok(())
}
