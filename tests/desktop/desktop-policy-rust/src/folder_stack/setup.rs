use super::*;
fn instrument(ctx: &Context) -> Result<()> {
    let target = ctx.root.0.join("assets/shell/FolderStack.qml");
    let original = fs::read_to_string(&target)?;
    let anchor = "    id:root";
    let gate = "onStarted:{received=false;write(JSON.stringify(request)+\"\\n\");}";
    need(
        original.matches(anchor).count() == 1 && original.matches(gate).count() == 2,
        "Folder Stack instrumentation anchors changed",
    )?;
    let aliases = "\n    property alias fixtureListing:worker\n    property alias fixtureAction:actionWorker\n    \
        property bool fixtureHoldListing:false";
    let modified = original.replacen(anchor, &(anchor.to_owned() + aliases), 1).replacen(gate,
        "onStarted:{received=false;if(!root.fixtureHoldListing)write(JSON.stringify(request)+\"\\n\");}", 1);
    fs::write(&target, &modified)?;
    need(modified.replacen(aliases, "", 1).replacen(
        "onStarted:{received=false;if(!root.fixtureHoldListing)write(JSON.stringify(request)+\"\\n\");}", gate,
            1) == original,
        "Folder Stack fixture instrumentation did not round trip")?;
    save(
        &ctx.opt.output.join("instrumentation.json"),
        &json!({"originalSha256":format!("{:x}", Sha256::digest(original.as_bytes())),
        "modifiedSha256":format!("{:x}", Sha256::digest(modified.as_bytes())),"roundtrip":true,
        "scope":
            "Read-only Process aliases and initial listing stdin gate; production provider and action path unchanged"}),
    )
}

pub(super) fn configure(ctx: &mut Context) -> Result<()> {
    for (key, value) in [
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("XDG_CURRENT_DESKTOP", "GNOME"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
    ] {
        ctx.vars.insert(key.into(), value.into());
    }
    ctx.vars.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}", ctx.root.0.join("absent-system").display()),
    );
    ctx.vars.insert(
        "PULSE_SERVER".into(),
        format!("unix:{}", ctx.root.0.join("absent-audio").display()),
    );
    if let Some(client) = &ctx.opt.client {
        ctx.vars.insert("LUMEN_FILES_BIN".into(), path(client));
    }
    ctx.vars
        .insert("XDG_DATA_DIRS".into(), ctx.vars["XDG_DATA_HOME"].clone());
    ctx.checked("output HEADLESS-1 resolution 1280x900 position 0 0")?;
    ctx.checked("output HEADLESS-2 disable")?;
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["dark"],
        "preferences":{"reduceMotion":true}}),
    )?;
    instrument(ctx)?;
    Ok(())
}
fn create_mixed(docs: &Path) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let alpha = docs.join("Alpha # ü.txt");
    fs::write(&alpha, "captured alpha")?;
    let beta = docs.join("Beta.txt");
    fs::write(&beta, "captured beta")?;
    let child = docs.join("Child");
    fs::create_dir(&child)?;
    fs::write(child.join("inside.txt"), "owned child")?;
    let link = docs.join("Link.txt");
    symlink(&alpha, &link)?;
    fs::write(docs.join("picture.png"), b"only synthetic icon metadata")?;
    Ok((alpha, child, link))
}
fn observe(ctx: &Context) -> Result<PathBuf> {
    let apps = ctx.root.0.join("XDG_DATA_HOME/applications");
    fs::create_dir_all(&apps)?;
    let opened = ctx.opt.output.join("opened.jsonl");
    let observer = std::env::current_exe()?
        .parent()
        .ok_or("Fixture binary directory missing")?
        .join("dock_offer_observer");
    fs::write(
        apps.join("lumen-stack-observer.desktop"),
        format!(
            "[Desktop Entry]\nType=Application\nName=Stack Observer\nExec={} {} \
                %U\nMimeType=text/plain;\nTerminal=false\n",
            observer.display(),
            opened.display()
        ),
    )?;
    fs::write(
        ctx.root.0.join("XDG_CONFIG_HOME/mimeapps.list"),
        "[Default Applications]\ntext/plain=lumen-stack-observer.desktop;\n",
    )?;
    Ok(opened)
}
pub(super) fn start(ctx: &mut Context) -> Result<()> {
    let qml = path(&ctx.qml);
    ctx.launch("quickshell", &["-p", &qml], "folder-stack-shell.log", false)?;
    ctx.launch(
        "wtype",
        &["-s", "120000"],
        "folder-stack-keyboard.log",
        false,
    )?;
    ctx.pointer_start()?;
    wait("Folder Stack IPC", || {
        Ok((state(ctx)?["generation"].as_i64().is_some()).then_some(()))
    })?;
    Ok(())
}
pub(super) struct Folders {
    pub(super) docs: PathBuf,
    pub(super) alpha: PathBuf,
    pub(super) child: PathBuf,
    pub(super) link: PathBuf,
    pub(super) huge: PathBuf,
    pub(super) empty: PathBuf,
    pub(super) opened: PathBuf,
}
pub(super) fn prepare(ctx: &Context) -> Result<Folders> {
    let home = ctx.root.0.join("HOME");
    let docs = home.join("Mixed");
    fs::create_dir(&docs)?;
    let (alpha, child, link) = create_mixed(&docs)?;
    let empty = home.join("Empty");
    fs::create_dir(&empty)?;
    let huge = home.join("Huge");
    fs::create_dir(&huge)?;
    for index in 0..5005 {
        fs::write(huge.join(format!("item-{index:05}.txt")), index.to_string())?;
    }
    let opened = observe(ctx)?;
    Ok(Folders {
        docs,
        alpha,
        child,
        link,
        huge,
        empty,
        opened,
    })
}
