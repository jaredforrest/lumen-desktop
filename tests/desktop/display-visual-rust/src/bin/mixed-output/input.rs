use super::*;
pub(super) fn native(
    f: &mut Session,
    pointer: usize,
    qml: &Path,
    box_: &Value,
    before: &Value,
) -> Result<()> {
    let target = &before["action"];
    click(
        f,
        pointer,
        number(box_, "x")? + number(target, "x")? + number(target, "width")? / 2.0,
        number(box_, "y")? + number(target, "y")? + number(target, "height")? / 2.0,
    )?;
    wait("native action", 15, || {
        Ok((state(&f, &qml)?["actions"].as_i64()
            == Some(before["actions"].as_i64().unwrap_or(0) + 1))
        .then_some(()))
    })?;
    Ok(())
}
pub(super) fn fullscreen(
    f: &mut Session,
    pointer: usize,
    title: &str,
    identity: i64,
    current: &Value,
) -> Result<()> {
    let box_ = &current["rect"];
    click(
        f,
        pointer,
        number(box_, "x")? + 60.0,
        number(box_, "y")? - 16.0,
    )?;
    wait("native fullscreen", 15, || {
        Ok(f.window(title)?.filter(|n| n["fullscreen_mode"] != 0))
    })?;
    f.ipc(&format!("[con_id={identity}] lumen_window fullscreen"))?;
    wait("native fullscreen restore", 15, || {
        Ok(f.window(title)?
            .filter(|n| n["fullscreen_mode"] == 0 && n["rect"] == current["rect"]))
    })?;
    Ok(())
}
pub(super) fn search(
    f: &mut Session,
    pointer: usize,
    qml: &Path,
    box_: &Value,
    before: &Value,
    title: &str,
) -> Result<()> {
    let target = &before["search"];
    ensure(!target.is_null(), "Help search target missing")?;
    click(
        f,
        pointer,
        number(box_, "x")? + number(target, "x")? + number(target, "width")? / 2.0,
        number(box_, "y")? + number(target, "y")? + number(target, "height")? / 2.0,
    )?;
    wait("owned search focus", 15, || {
        Ok((state(&f, &qml)?["search"]["focused"] == true
            && f.window(title)?.is_some_and(|n| n["focused"] == true))
        .then_some(()))
    })?;
    Ok(())
}
pub(super) fn type_query(f: &Session, qml: &Path, before: &Value) -> Result<()> {
    f.call("wtype", &["-k", "End", "-k", "a"])?;
    wait("owned typed query", 15, || {
        Ok((state(&f, &qml)?["query"].as_str()
            == Some(&format!("{}a", before["query"].as_str().unwrap_or(""))))
        .then_some(()))
    })?;
    Ok(())
}
pub(super) fn close(f: &mut Session, pointer: usize, qml: &Path, title: &str) -> Result<()> {
    let box_ = f.window(title)?.ok_or("Owned window missing")?["rect"].clone();
    f.ipc(&format!(
        "seat seat0 cursor set {} {}",
        integer(&box_, "x")? + 20,
        integer(&box_, "y")? + 24
    ))?;
    f.write(pointer, "m 0 0\np\n")?;
    wait("held close button", 15, || {
        Ok((state(&f, &qml)?["held"] == true).then_some(()))
    })?;
    f.write(pointer, "m 100 0\nm 0 0\nr\n")?;
    wait("close cancellation", 15, || {
        Ok((state(&f, &qml)?["held"] == false).then_some(()))
    })?;
    ensure(
        f.window(title)?.is_some(),
        "Owned window closed after cancelled press",
    )?;
    finish_close(f, pointer, title, &box_)
}
fn finish_close(f: &mut Session, pointer: usize, title: &str, box_: &Value) -> Result<()> {
    click(
        f,
        pointer,
        number(box_, "x")? + 20.0,
        number(box_, "y")? + 24.0,
    )?;
    wait("owned close", 15, || {
        Ok(f.window(title)?.is_none().then_some(()))
    })?;
    Ok(())
}
