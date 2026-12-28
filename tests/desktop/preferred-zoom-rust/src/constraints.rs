use super::*;

pub(super) fn small_output(f: &mut Fixture) -> Result<()> {
    f.reset()?;
    f.action("preferred-size 2000 1600")?;
    f.ipc(&format!(
        "{}move container to output HEADLESS-2",
        f.identity
    ))?;
    f.action("zoom")?;
    let small = wait("small output Zoom", || {
        let n = f.node()?;
        Ok((n["lumen_state"]["zoomed"] == true).then_some(n))
    })?;
    ensure(
        Fixture::client(&small).0 <= 800 && Fixture::client(&small).1 < 600,
        "Preferred size exceeds smaller output",
    )?;
    f.record(json!({"case":"oversized preferred client fits smaller output","window":small}));
    f.action("restore")?;
    Ok(())
}

pub(super) fn shrink(f: &mut Fixture) -> Result<()> {
    f.ipc("output HEADLESS-2 resolution 650x480")?;
    wait("actual output shrink", || {
        let outputs: Value =
            serde_json::from_str(&f.call("swaymsg", &["-r", "-t", "get_outputs"])?)?;
        Ok(outputs
            .as_array()
            .and_then(|rows| rows.iter().find(|n| n["name"] == "HEADLESS-2"))
            .is_some_and(|n| n["rect"]["width"] == 650)
            .then_some(()))
    })?;
    f.action("zoom")?;
    let shrunk = wait("Zoom respects changed output size", || {
        let n = f.node()?;
        Ok((n["lumen_state"]["zoomed"] == true
            && Fixture::client(&n).0 <= 650
            && Fixture::client(&n).1 < 480)
            .then_some(n))
    })?;
    f.record(json!({"case":"actual output shrink before Zoom","window":shrunk}));
    f.action("restore")?;
    f.ipc(&format!(
        "{}move container to output HEADLESS-1",
        f.identity
    ))?;
    Ok(())
}

pub(super) fn minimum(f: &mut Fixture) -> Result<()> {
    f.reset()?;
    f.action("preferred-size 640 440")?;
    f.invoke("minSize", &["700", "500"])?;
    thread::sleep(Duration::from_millis(150));
    f.action("zoom")?;
    wait("protocol minimum clamps preferred client", || {
        Ok((Fixture::client(&f.node()?) == (700, 500)).then_some(()))
    })?;
    f.record(json!({"case":"actual protocol minimum constraints","window":f.node()?}));
    f.action("restore")?;
    f.invoke("minSize", &["1", "1"])?;
    Ok(())
}

pub(super) fn rename(f: &mut Fixture) -> Result<()> {
    f.invoke("title", &["Renamed Zoom Fixture"])?;
    wait("owner title change", || {
        Ok(f.find(|n| n["name"] == "Renamed Zoom Fixture")?
            .is_some()
            .then_some(()))
    })?;
    let stale = f.register("Preferred Zoom Fixture")?;
    ensure(
        stale.get("error").is_some(),
        "Stale helper registration accepted",
    )?;
    let renamed = f
        .find(|n| n["id"] == f.cid)?
        .ok_or("Renamed subject absent")?;
    ensure(
        renamed["name"] == "Renamed Zoom Fixture",
        "Title did not change",
    )?;
    f.record(
        json!({"case":"captured helper rejects changed title","response":stale,"window":renamed}),
    );
    f.invoke("title", &["Preferred Zoom Fixture"])?;
    wait("restored title", || f.subject())?;
    Ok(())
}

pub(super) fn invalid(f: &mut Fixture) -> Result<()> {
    for value in ["0 440", "640 0", "32769 440", "640x 440"] {
        let failure = f.raw(&format!(
            "{}lumen_window preferred-size {value}",
            f.identity
        ))?;
        ensure(
            !failure
                .as_array()
                .is_some_and(|rows| rows.iter().all(|r| r["success"] == true)),
            format!("Invalid preferred dimensions accepted: {value}"),
        )?;
    }
    f.record(json!({"case":"invalid preferred dimensions reject"}));
    Ok(())
}

pub(super) fn oversize(f: &mut Fixture) -> Result<()> {
    f.invoke("minSize", &["1500", "1000"])?;
    wait("minimum exceeds usable workspace capability", || {
        Ok((f.node()?["lumen_state"]["preferred_zoom"] != true).then_some(()))
    })?;
    let failure = f.raw(&format!("{}lumen_window zoom", f.identity))?;
    ensure(
        !failure
            .as_array()
            .is_some_and(|rows| rows.iter().all(|r| r["success"] == true)),
        "Oversized minimum Zoom accepted",
    )?;
    f.record(
        json!({"case":"minimum beyond workspace truthfully disables Zoom","response":failure}),
    );
    f.invoke("minSize", &["1", "1"])?;
    Ok(())
}
