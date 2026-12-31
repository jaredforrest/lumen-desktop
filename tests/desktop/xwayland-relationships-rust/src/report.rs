use super::*;

pub(super) fn unknown_pids(f: &mut Fixture) -> Result<()> {
    require(
        f.clients[0].state()?["xres"] == false && f.clients[1].state()?["xres"] == false,
        "XRes unexpectedly available",
    )?;
    require(
        f.node(0, 0)?.ok_or("First surface missing")?["pid"] == 0
            && f.node(1, 0)?.ok_or("Second surface missing")?["pid"] == 0,
        "Unknown XRes PID did not remain zero",
    )?;
    Ok(())
}

pub(super) fn unknown_parent(f: &mut Fixture) -> Result<()> {
    let parent = f.xid(0, 0)?;
    f.command(0, "parent", 1, parent)?;
    f.command(0, "property", 1, 1)?;
    f.map(0, 1)?;
    require(
        f.relation(0, 1)?
            == json!({"version":1,"parent_supported":false,"parent":null,"modal":null}),
        "Unknown-PID relationship unexpectedly supported",
    )?;
    f.focus(0, 0, None)?;
    f.type_only(0, 0, &[(0, 1), (1, 0)])?;
    f.checks.push("Actual XRes-disabled server leaves unknown-PID ancestry/modal unavailable and preserves explicit \
        key recipient");
    Ok(())
}

pub(super) fn final_tree(f: &mut Fixture) -> Result<()> {
    fs::write(
        "/artifacts/final-tree.json",
        serde_json::to_vec_pretty(&f.tree()?)?,
    )?;
    let parent = f.xid(0, 0)?;
    f.command(0, "parent", 1, parent)?;
    f.command(0, "property", 1, 1)?;
    Ok(())
}

pub(super) fn shutdown(f: &mut Fixture) -> Result<()> {
    f.sway.terminate()?;
    let sway = f.sway.wait(5)?;
    let first = f.clients[0].wait_exit(5)?;
    let second = f.clients[1].wait_exit(5)?;
    require(
        sway.success() && first.success() && second.success(),
        "Sway or X11 client failed clean shutdown",
    )?;
    require(
        !Path::new(f.env.get("SWAYSOCK").ok_or("Missing compositor socket")?).exists(),
        "Private Sway socket leaked",
    )?;
    f.checks.push("Actual compositor SIGTERM exit with live X11 parent/modal clients detaches listeners cleanly and \
        removes private socket");
    Ok(())
}

pub(super) fn renderer(options: &Options) -> Result<()> {
    if options.effects {
        let log = fs::read_to_string("/artifacts/sway.log")?;
        for expected in [
            "Creating scenefx FX renderer",
            "GL renderer: llvmpipe",
            "FX RENDERER: Shaders Initialized Successfully",
            "Trying udmabuf allocator",
            "Created GL FBO for buffer",
        ] {
            require(
                log.contains(expected),
                format!("Effects rendering evidence missing: {expected}"),
            )?;
        }
    }
    Ok(())
}

pub(super) fn receipt(options: &Options, f: &mut Fixture) -> Result<()> {
    let packages = [
        ("compositor", &options.sway),
        ("client", &options.client),
        ("keyboard", &options.keyboard),
        ("xwayland", &options.xwayland),
    ]
    .into_iter()
    .map(|(name, path)| {
        Ok((
            name.to_owned(),
            json!({"path":path,"sha256":file_hash(path)?}),
        ))
    })
    .collect::<Result<serde_json::Map<String, Value>>>()?;
    let report = json!({
        "passed":true, "checks":f.checks, "sourceRevision":options.revision,
        "effects":options.effects, "withoutXRes":options.without_xres, "projection":options.projection,
            "transfer":options.transfer,
        "transferFixtureSha256":if options.transfer {
            Some(file_hash(Path::new("/source/tests/desktop/xwayland-relationships-rust/src/transfer.rs"))?)}else{None},
        "projectionFixtureSha256":if options.projection {
            Some(file_hash(Path::new("/source/tests/desktop/xwayland-relationships-rust/src/projection.rs"))?)}
        else{None},
        "fixtureSha256":file_hash(Path::new("/source/tests/desktop/xwayland-relationships-rust/src/main.rs"))?,
        "packages":packages,
        "scope":"Private actual Xwayland server/XRes/WM hints and physical key recipients; hints are not authenticated \
            application or document identity",
    });
    fs::write(
        "/artifacts/result.json",
        format!("{}\n", serde_json::to_string_pretty(&report)?),
    )?;
    println!(
        "PASS actual Xwayland relationships {} checks",
        report["checks"].as_array().unwrap().len()
    );
    Ok(())
}
