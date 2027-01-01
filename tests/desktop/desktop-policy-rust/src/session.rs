use super::*;
pub(super) fn setup(opt: Options) -> Result<Context> {
    if !opt.output.exists() {
        fs::create_dir(&opt.output)?;
    }
    let repo = env::current_dir()?;
    let original_socket = env::var("SWAYSOCK").ok();
    let root = Private::new()?;
    let vars = environment::prepare(&opt, &root)?;
    let swaymsg = opt
        .sway
        .parent()
        .ok_or("Missing sway bin directory")?
        .join("swaymsg");
    let qml = root.0.join("shell.qml");
    let mut ctx = Context {
        opt,
        root,
        repo,
        vars,
        swaymsg,
        qml,
        children: Vec::new(),
        pointer: None,
        held: false,
        position: (0., 0.),
        original_socket,
    };
    compositor::start(&mut ctx)?;
    prepare_scene(&mut ctx)?;
    Ok(ctx)
}
fn prepare_scene(ctx: &mut Context) -> Result<()> {
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{}}),
    )?;
    ctx.vars.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        path(&ctx.root.0.join("appearance.json")),
    );
    copy_tree(
        &ctx.repo.join("res/lumen-desktop"),
        &ctx.root.0.join("assets"),
    )?;
    if ctx.opt.scenario == "typography" {
        let documents = ctx.root.0.join("Documents");
        fs::create_dir(&documents)?;
        fs::write(
            documents.join("An ordinary document.txt"),
            "Private fixture unchanged\n",
        )?;
        fs::write(
            documents.join("Another document.txt"),
            "Second private document\n",
        )?;
        ctx.vars
            .insert("LUMEN_FIXTURE_DOCUMENTS".into(), path(&documents));
        save(
            &ctx.root.0.join("appearance.json"),
            &json!({"font":palette["font"],"palette":palette["light"],"preferences":{"textScale":1.5,
                        "reduceMotion":true,"reduceTransparency":true}}),
        )?;
    }
    if ctx.opt.scenario == "desktop-typography" {
        desktop_typography::prepare(ctx, &palette)?;
    }
    let scene = scenarios::lookup(&ctx.opt.scenario)?.scene;
    if matches!(
        ctx.opt.scenario.as_str(),
        "launcher-typography" | "live-overlay-appearance"
    ) {
        fs::write(
            ctx.root.0.join("OverlayShell.qml"),
            include_str!("../OverlayShell.qml"),
        )?;
    }
    fs::write(&ctx.qml, scene)?;
    Ok(())
}
