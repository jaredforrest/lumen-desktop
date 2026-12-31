use super::*;
pub(super) fn setup(ctx: &mut Context, native: bool) -> Result<(Value, usize, PathBuf)> {
    let palette_data = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    palette(ctx, &palette_data, "light", false)?;
    ctx.checked(
        "output HEADLESS-1 resolution 2000x900; output HEADLESS-2 disable; focus output HEADLESS-1",
    )?;
    ctx.vars.insert(
        "LUMEN_UNIFIED_OWNED_HEADERS".into(),
        if native { "0" } else { "1" }.into(),
    );
    ctx.vars.insert(
        "LUMEN_NATIVE_WINDOW_CONTROLS".into(),
        if native { "1" } else { "0" }.into(),
    );
    ctx.vars
        .insert("LUMEN_NATIVE_WINDOW_ACTIONS".into(), "0".into());
    ctx.vars.insert("LUMEN_FILE_SERVICE".into(), "0".into());
    ctx.vars.insert("LUMEN_LAUNCH_SCOPES".into(), "0".into());
    ctx.vars
        .insert("LUMEN_NEARBY_SHARING_PROVIDER".into(), "".into());
    let keyboard = path(
        ctx.opt
            .keyboard
            .as_ref()
            .ok_or("Missing physical keyboard driver")?,
    );
    let keyboard_index = ctx.launch(&keyboard, &[], "keyboard.log", true)?;
    wait("virtual keyboard ready", || {
        Ok(
            (fs::read_to_string(ctx.opt.output.join("keyboard.log"))?.contains("ready"))
                .then_some(()),
        )
    })?;
    let folder = ctx.root.0.join("HOME/Documents");
    fs::create_dir_all(&folder)?;
    fs::write(
        folder.join("Private document.txt"),
        "Unchanged private fixture\n",
    )?;
    Ok((palette_data, keyboard_index, folder))
}
pub(super) fn windows(ctx: &mut Context, folder: &Path) -> Result<BTreeMap<&'static str, usize>> {
    let mut clients = BTreeMap::new();
    for (column, kind) in ["Files", "Settings", "Calendar"].into_iter().enumerate() {
        let qml = ctx.root.0.join(format!("{kind}.qml"));
        fs::copy(&ctx.qml, &qml)?;
        ctx.vars.insert("OWNED_INACTIVE_KIND".into(), kind.into());
        let index = ctx.launch(
            "quickshell",
            &["--no-duplicate", "-p", &path(&qml)],
            &format!("{kind}.log"),
            false,
        )?;
        clients.insert(kind, index);
        wait(&format!("{kind} fixture listing"), || {
            Ok((ipc(ctx, kind, "ready", &[])? == "ready").then_some(()))
        })?;
        let pid = ctx.children[index].0.id();
        let node = wait(&format!("{kind} native client"), || {
            exact_node(ctx, kind, false, pid)
        })?;
        ctx.checked(&format!("[con_id={}] resize set width 480 px height 650 px, move absolute position {} px 100 px",
                node["id"], column * 500 + 10))?;
    }
    ipc(ctx, "Files", "selectDocument", &[])?;
    wait("private document selection", || {
        Ok((state(ctx, "Files", false)?["selectedPaths"]
            == json!([path(&folder.join("Private document.txt"))]))
        .then_some(()))
    })?;
    ipc(ctx, "Files", "openUtility", &[])?;
    let files_pid = ctx.children[clients["Files"]].0.id();
    let utility = wait("File Info native client", || {
        exact_node(ctx, "Files", true, files_pid)
    })?;
    ctx.checked(&format!(
        "[con_id={}] move absolute position 1520 px 100 px",
        utility["id"]
    ))?;
    Ok(clients)
}
pub(super) fn appearance(
    ctx: &mut Context,
    palette_data: &Value,
    mode: &str,
    opaque: bool,
) -> Result<()> {
    palette(ctx, palette_data, mode, opaque)?;
    wait("all clients use live appearance", || {
        let matching = ["Files", "Settings", "Calendar"].into_iter().all(|kind| {
            state(ctx, kind, false)
                .is_ok_and(|value| value["dark"] == (mode == "dark") && value["opaque"] == opaque)
        });
        Ok(matching.then_some(()))
    })?;
    Ok(())
}
