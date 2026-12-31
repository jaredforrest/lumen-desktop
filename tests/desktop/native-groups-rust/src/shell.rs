use super::*;

pub(super) fn assets(repo: &std::path::Path, ctx: &mut Context) -> Result<()> {
    let appearance = Path::new(
        ctx.vars
            .get("XDG_STATE_HOME")
            .ok_or("Private state missing")?,
    )
    .join("lumen-desktop");
    fs::create_dir(&appearance)?;
    save(
        &appearance.join("appearance.json"),
        &json!({"font":"sans-serif","palette":{"background":"#242426","surface":"#303033","field":"#363639",
                    "text":"#eeeeef","muted":"#aaaab0","border":"#505054","hover":"#414145","accent":"#007aff",
                    "selectedText":"#ffffff"},"preferences":{"mode":"dark","reduceMotion":true}}),
    )?;
    let assets = if matches!(
        ctx.opt.scenario.as_str(),
        "presentation"
            | "desktop-transfer"
            | "desktop-transfer-unsupported"
            | "desktop-transfer-layer"
    ) {
        PathBuf::from(
            ctx.vars
                .get("LUMEN_DESKTOP_ASSETS")
                .ok_or("Installed desktop assets required")?,
        )
    } else {
        repo.join("res/lumen-desktop")
    };
    copy_tree(&assets, &ctx.root.0.join("assets"))?;
    Ok(())
}

pub(super) fn launch_shell(ctx: &mut Context) -> Result<()> {
    let qml = if ctx.opt.scenario == "selector" {
        include_str!("../selector.qml")
    } else if ctx.opt.scenario.starts_with("desktop-transfer") {
        include_str!("../desktop-transfer.qml")
    } else if ctx.opt.scenario == "presentation" {
        include_str!("../presentation.qml")
    } else {
        include_str!("../membership.qml")
    };
    fs::write(&ctx.qml, qml)?;
    let qml_path = ctx.qml.clone();
    let shell = ctx.launch(
        Path::new("quickshell"),
        &["-p", &text(&qml_path)],
        if ctx.opt.scenario == "selector" {
            "selector.log"
        } else {
            "membership.log"
        },
        false,
    )?;
    ctx.shell_pid = ctx.procs[shell].0.id();
    Ok(())
}
