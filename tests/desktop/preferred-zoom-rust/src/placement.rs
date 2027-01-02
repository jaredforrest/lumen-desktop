use super::*;

pub(super) fn unregistered(f: &mut Fixture, before: &Value) -> Result<()> {
    let failure = f.raw(&format!("{}lumen_window zoom", f.identity))?;
    ensure(
        !failure
            .as_array()
            .is_some_and(|rows| rows.iter().all(|r| r["success"] == true))
            && Fixture::saved(&f.node()?) == *before,
        "Unregistered Zoom changed placement",
    )?;
    f.record(
        json!({"case":"unregistered rejects without resize","before":before,"result":failure}),
    );
    Ok(())
}

pub(super) fn foreign(f: &mut Fixture) -> Result<()> {
    f.launch(
        "foot",
        &[
            "-o",
            "resize-by-cells=no",
            "--app-id=foreign-zoom-fixture",
            "sleep",
            "60",
        ],
        "foreign.log",
        false,
    )?;
    let foreign = wait("actual unregistered foreign application", || f.foreign())?;
    let foreign_before = Fixture::saved(&foreign);
    let foreign_identity = format!("[con_id={} pid={}] ", foreign["id"], foreign["pid"]);
    let failure = f.raw(&format!("{foreign_identity}lumen_window zoom"))?;
    let after = f.foreign()?.ok_or("Foreign vanished")?;
    ensure(
        !failure
            .as_array()
            .is_some_and(|rows| rows.iter().all(|r| r["success"] == true))
            && Fixture::saved(&after) == foreign_before
            && after["lumen_state"]["preferred_zoom"] != true,
        "Foreign preferred size inferred",
    )?;
    f.record(json!({"case":"actual foreign app has no inferred preferred size","window":after,"response":failure}));
    f.ipc(&format!("{foreign_identity}lumen_window close"))?;
    wait("foreign disposable app closes", || {
        Ok(f.foreign()?.is_none().then_some(()))
    })?;
    f.ipc(&format!("{}focus", f.identity))?;
    Ok(())
}

pub(super) fn registration(f: &mut Fixture) -> Result<()> {
    let registration = f.register("Preferred Zoom Fixture")?;
    ensure(
        registration["preferredSize"] == json!({"width":640,"height":440})
            && registration["container"] == f.cid
            && registration["pid"] == f.owner_pid,
        format!("Preferred registration: {registration}"),
    )?;
    f.record(
        json!({"case":"actual same-owner helper preferred registration","response":registration}),
    );
    wait("preferred capability", || {
        Ok((f.node()?["lumen_state"]["preferred_zoom"] == true).then_some(()))
    })?;
    Ok(())
}

pub(super) fn zoom(f: &mut Fixture, before: &Value) -> Result<Value> {
    f.action("zoom")?;
    wait("preferred client dimensions", || {
        let n = f.node()?;
        Ok((Fixture::client(&n) == (640, 440) && n["lumen_state"]["zoomed"] == true).then_some(()))
    })?;
    let zoom = Fixture::saved(&f.node()?);
    ensure(zoom != *before, "Zoom did not change placement")?;
    f.call(
        "grim",
        &[
            "-o",
            "HEADLESS-1",
            string_path(&f.opt.output.join("preferred-zoom.png"))?,
        ],
    )?;
    f.action("zoom")?;
    wait("second Zoom restores exact original", || {
        Ok((Fixture::saved(&f.node()?) == *before).then_some(()))
    })?;
    f.record(
        json!({"case":"registered client size and toggle restore","original":before,"zoom":zoom}),
    );
    Ok(zoom)
}

pub(super) fn fill(f: &mut Fixture, before: &Value, zoom: &Value) -> Result<()> {
    f.action("fill")?;
    wait("Fill", || {
        Ok((f.node()?["lumen_state"]["filled"] == true).then_some(()))
    })?;
    let filled = Fixture::saved(&f.node()?);
    ensure(
        filled != *zoom && f.node()?["lumen_state"]["zoomed"] != true,
        "Fill retained Zoom",
    )?;
    f.action("restore")?;
    wait("Fill restore", || {
        Ok((Fixture::saved(&f.node()?) == *before).then_some(()))
    })?;
    work_area(f, before)
}

fn expect_fill(f: &Fixture, width: i64, height: i64, top: i64) -> Result<()> {
    wait("Fill tracks the usable workspace", || {
        let n = f.node()?;
        let y = top + integer(&n["deco_rect"]["height"])?;
        Ok((n["lumen_state"]["filled"] == true
            && n["lumen_state"]["zoomed"] == false
            && n["rect"] == json!({"x": 0, "y": y, "width": width, "height": height - y}))
        .then_some(()))
    })
}

fn work_area(f: &mut Fixture, before: &Value) -> Result<()> {
    f.action("fill")?;
    expect_fill(f, 1280, 900, 0)?;
    f.ipc("output HEADLESS-1 resolution 960x720")?;
    expect_fill(f, 960, 720, 0)?;
    f.ipc("gaps top current set 48")?;
    expect_fill(f, 960, 720, 48)?;
    f.ipc("gaps top current set 0")?;
    expect_fill(f, 960, 720, 0)?;
    f.ipc("output HEADLESS-1 resolution 1280x900")?;
    expect_fill(f, 1280, 900, 0)?;
    stale_fill(f, before)
}

fn stale_fill(f: &mut Fixture, before: &Value) -> Result<()> {
    f.ipc(&format!("{}resize set 720 px 540 px", f.identity))?;
    wait("stale Fill geometry", || {
        Ok((f.node()?["rect"]["width"] == 720).then_some(()))
    })?;
    f.action("fill")?;
    expect_fill(f, 1280, 900, 0)?;
    f.action("fill")?;
    wait(
        "second Fill restores original after resolution change",
        || Ok((Fixture::saved(&f.node()?) == *before).then_some(())),
    )?;
    f.record(json!({"case":"Fill follows work area and repairs stale geometry in one action"}));
    Ok(())
}

pub(super) fn restore(f: &mut Fixture, before: &Value) -> Result<()> {
    for placement in ["fill", "left"] {
        f.action("zoom")?;
        wait("Zoom before placement", || {
            Ok((f.node()?["lumen_state"]["zoomed"] == true).then_some(()))
        })?;
        f.action(placement)?;
        wait("placement clears Zoom", || {
            Ok((f.node()?["lumen_state"]["zoomed"] != true).then_some(()))
        })?;
        f.action("restore")?;
        wait("placement retains original restore", || {
            Ok((Fixture::saved(&f.node()?) == *before).then_some(()))
        })?;
        f.record(json!({"case":format!("Zoom then {placement} retains original restore")}));
    }
    Ok(())
}
