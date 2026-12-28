use super::*;

pub(super) fn layout(f: &Session, qml: &Path) -> Result<Value> {
    let layout = state(f, qml)?["bar"]["layout"].clone();
    for key in ["panelWidth", "panelHeight"] {
        ensure(
            layout[key].as_f64().unwrap_or_default() > 0.,
            format!("Capture report {key}"),
        )?;
    }
    let x = layout["x"].as_f64().ok_or("Layout x")?;
    let y = layout["y"].as_f64().ok_or("Layout y")?;
    ensure(
        x >= 0.
            && y >= 0.
            && x + layout["panelWidth"].as_f64().ok_or("Panel width")?
                <= layout["width"].as_f64().ok_or("Layout width")? + 2.
            && y + layout["panelHeight"].as_f64().ok_or("Panel height")?
                <= layout["height"].as_f64().ok_or("Layout height")? + 2.,
        "Capture report escaped viewport",
    )?;
    Ok(layout)
}

pub(super) fn client(f: &Session, pid: u32) -> Result<Option<Value>> {
    fn visit(node: &Value, pid: u32) -> Option<Value> {
        if node["pid"].as_u64() == Some(pid as u64) && node["name"] == "Capture return target" {
            return Some(node.clone());
        }
        for key in ["nodes", "floating_nodes"] {
            for child in node[key].as_array().into_iter().flatten() {
                if let Some(found) = visit(child, pid) {
                    return Some(found);
                }
            }
        }
        None
    }
    Ok(visit(&f.tree()?, pid))
}
pub(super) fn available(rows: &Value) -> bool {
    rows["capture"]["available"] == true
}
pub(super) fn click(
    f: &mut Session,
    pointer: usize,
    rect: &Value,
    qml: &Path,
    hover: bool,
) -> Result<()> {
    let x = rect["x"].as_f64().ok_or("Missing click x")?
        + rect["w"].as_f64().ok_or("Missing click width")? / 2.;
    let y = rect["y"].as_f64().ok_or("Missing click y")?
        + rect["h"].as_f64().ok_or("Missing click height")? / 2.;
    ensure(
        rect["w"].as_f64().unwrap_or_default() > 0. && rect["h"].as_f64().unwrap_or_default() > 0.,
        "Click target has no area",
    )?;
    f.ipc(&format!("seat seat0 cursor set {} {}", x as i64, y as i64))?;
    f.write(pointer, "m 0.5 0.5\n")?;
    if hover {
        wait("physical pointer hover", 15, || {
            Ok((state(f, qml)?["bar"]["indicator"]["hovered"] == true).then_some(()))
        })?;
    }
    f.write(pointer, "p\nr\n")
}
pub(super) fn escape(f: &Session, qml: &Path, pid: u32, con_id: u64) -> Result<()> {
    f.call("wtype", &["-k", "Escape"])?;
    wait("physical report dismissal", 15, || {
        Ok((state(f, qml)?["bar"]["menu"] == "").then_some(()))
    })?;
    wait("exact return focus", 15, || {
        Ok(client(f, pid)?
            .filter(|v| v["id"].as_u64() == Some(con_id) && v["focused"] == true)
            .map(|_| ()))
    })
}
pub(super) fn report(f: &Session, qml: &Path, atspi: &Connection, label: &str) -> Result<Value> {
    wait("capture panel routing", 15, || {
        let value = state(f, qml)?;
        Ok((value["bar"]["kind"] == "Capture" && value["bar"]["menu"] == "Capture").then_some(()))
    })?;
    f.capture(
        &f.out.join(format!("{label}-before-accessibility.png")),
        &[],
    )?;
    wait("capture report title", 15, || {
        named(atspi, "Capture observations", &f.out)
    })?;
    wait("capture active-link text", 15, || {
        named(atspi, "Active PipeWire capture links", &f.out)
    })?;
    let layout = layout(f, qml)?;
    f.capture(&f.out.join(format!("{label}.png")), &[])?;
    save(&f.out.join(format!("{label}-layout.json")), &layout)?;
    Ok(layout)
}
