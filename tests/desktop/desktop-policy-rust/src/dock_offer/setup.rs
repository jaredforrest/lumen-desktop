use super::*;
pub(super) fn environment(ctx: &mut Context) -> Result<()> {
    ctx.checked(
        "output HEADLESS-1 resolution 1280x900 position 0 0; output HEADLESS-2 disable; focus output HEADLESS-1")?;
    ctx.pointer_start()?;
    ctx.pointer_command("m 0 0")?;
    ctx.launch("wtype", &["-s", "120000"], "keyboard.log", false)?;
    wait("pointer capability", || {
        let seats = ctx.sway(&["-t", "get_seats"])?;
        Ok(seats
            .as_array()
            .and_then(|rows| {
                rows.iter().find(|seat| {
                    seat["capabilities"]
                        .as_i64()
                        .is_some_and(|bits| bits & 1 != 0)
                })
            })
            .cloned())
    })?;
    ctx.vars.insert("LUMEN_LAUNCH_SCOPES".into(), "0".into());
    ctx.vars.insert("XDG_CURRENT_DESKTOP".into(), "sway".into());
    ctx.vars.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/absent-system", ctx.root.0.display()),
    );
    ctx.vars.insert(
        "PULSE_SERVER".into(),
        format!("unix:{}/absent-audio", ctx.root.0.display()),
    );
    ctx.vars.insert(
        "XDG_DATA_DIRS".into(),
        ctx.vars
            .get("XDG_DATA_HOME")
            .ok_or("No XDG data root")?
            .clone(),
    );
    Ok(())
}
fn register(ctx: &Context, bin: &Path, opened: &Path) -> Result<()> {
    let observer = bin.join("dock_offer_observer");
    need(observer.is_file(), "Missing Rust offer observer")?;
    let apps =
        Path::new(ctx.vars.get("XDG_DATA_HOME").ok_or("No XDG data home")?).join("applications");
    fs::create_dir_all(&apps)?;
    for (name, mime) in [
        ("fixture-accept", "text/plain"),
        ("fixture-refuse", "image/png"),
    ] {
        fs::write(
            apps.join(format!("{name}.desktop")),
            format!(
                "[Desktop Entry]\nType=Application\nName=Offer Observer\nExec={} {} \
                    %U\nMimeType={mime};\nTerminal=false\n",
                observer.display(),
                opened.display()
            ),
        )?;
    }
    Ok(())
}
fn install(ctx: &mut Context, bin: &Path, busy: bool) -> Result<(PathBuf, PathBuf)> {
    let helper = installed(ctx, "lumen-dock-drop")?;
    let gate = ctx.root.0.join("release-helper");
    let gate_record = ctx.opt.output.join("busy-child.json");
    if busy {
        let bindir = ctx.root.0.join("bin");
        fs::create_dir(&bindir)?;
        symlink(bin.join("dock_offer_gate"), bindir.join("lumen-dock-drop"))?;
        ctx.vars.insert("LUMEN_DOCK_GATE_PATH".into(), path(&gate));
        ctx.vars
            .insert("LUMEN_DOCK_GATE_RECORD".into(), path(&gate_record));
        ctx.vars
            .insert("LUMEN_DOCK_GATE_HELPER".into(), path(&helper));
        ctx.vars.insert(
            "PATH".into(),
            format!(
                "{}:{}",
                bindir.display(),
                ctx.vars.get("PATH").ok_or("No PATH")?
            ),
        );
        save(
            &ctx.opt.output.join("busy-helper.json"),
            &json!({"helper":helper,"sha256":hash(&helper)?}),
        )?;
    }
    Ok((gate, gate_record))
}
fn launch(ctx: &mut Context) -> Result<(PathBuf, PathBuf, Value)> {
    instrument(ctx)?;
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{"reduceMotion":true,
                    "reduceTransparency":true}}),
    )?;
    let dock = ctx.root.0.join("dock-offer-dock.qml");
    fs::write(&dock, include_str!("../../dock_offer_dock.qml"))?;
    let peer = ctx.root.0.join("dock-offer-peer.qml");
    fs::write(&peer, include_str!("../../dock_offer_peer.qml"))?;
    ctx.launch("quickshell", &["-p", &path(&dock)], "dock.log", false)?;
    wait("Dock drop areas", || {
        Ok(state(ctx, &dock, "dockOffer").ok().filter(|row| {
            row["drops"]
                .as_array()
                .is_some_and(|items| items.len() == 2)
        }))
    })?;
    let index = ctx.launch("quickshell", &["-p", &path(&peer)], "peer.log", false)?;
    let pid = ctx.children[index].0.id();
    let node = wait("native offer peer", || {
        Ok(find_node(&ctx.tree()?, |row| {
            row["name"] == "Private URI offer peer"
                && row["pid"] == pid
                && row["window_rect"]["width"].as_i64().unwrap_or(0) > 0
        }))
    })?;
    let id = node["id"].clone();
    Ok((dock, peer, id))
}
pub(super) fn prepare(ctx: &mut Context, busy: bool) -> Result<Offer> {
    let docs = ctx.root.0.join("offers");
    fs::create_dir(&docs)?;
    let alpha = docs.join("Alpha # % ü.txt");
    let beta = docs.join("Beta.txt");
    let image = docs.join("pixel.png");
    fs::write(&alpha, "first captured offer")?;
    fs::write(&beta, "second captured offer")?;
    fs::copy(
        ctx.repo.join("res/lumen-desktop/shell/wallpaper.png"),
        &image,
    )?;
    let originals = [
        (alpha.clone(), hash(&alpha)?),
        (beta.clone(), hash(&beta)?),
        (image.clone(), hash(&image)?),
    ];
    let opened = ctx.opt.output.join("opened.jsonl");
    let exe = env::current_exe()?;
    let bin = exe.parent().ok_or("No fixture bin directory")?;
    register(ctx, bin, &opened)?;
    let (gate, gate_record) = install(ctx, bin, busy)?;
    let (dock, peer, id) = launch(ctx)?;
    let uris = vec![uri(&alpha)?, uri(&beta)?];
    Ok(Offer {
        dock,
        peer,
        id,
        opened,
        docs,
        alpha,
        beta,
        image,
        gate,
        gate_record,
        uris,
        originals,
    })
}
