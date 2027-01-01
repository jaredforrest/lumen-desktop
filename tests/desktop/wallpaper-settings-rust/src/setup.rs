use super::*;
#[path = "../../fixture-support/controls/appearance.rs"]
mod appearance;
#[path = "../../fixture-support/controls/asset_tree.rs"]
mod asset_tree;
#[path = "../../fixture-support/controls/headless.rs"]
mod headless;
#[path = "../../fixture-support/controls/settings.rs"]
mod settings;
use asset_tree::copy_tree;

pub(super) fn setup(opt: Options) -> Result<Driver> {
    fs::create_dir(&opt.output)?;
    let (mut vars, runtime) = environment(&opt)?;
    appearance::install(&opt, &mut vars, json!({}))?;
    let package = settings::install(&opt, &mut vars, "share/lumen-wallpaper-settings-fixture")?;
    let qml = opt.output.join("shell.qml");
    fs::copy(package.join("fixture.qml"), &qml)?;
    let red = opt.output.join("red image.png");
    let blue = opt.output.join("blue $(echo injected); ' #.png");
    solid_png(&red, 160, 100, [200, 30, 20])?;
    solid_png(&blue, 100, 160, [20, 40, 210])?;
    vars.insert("LUMEN_WALLPAPER_FALLBACK".into(), red.display().to_string());
    let out = opt.output.clone();
    Ok(Driver {
        opt,
        vars,
        runtime,
        out,
        qml,
        processes: Vec::new(),
        pointer: None,
    })
}
fn environment(opt: &Options) -> Result<(Environment, PathBuf)> {
    let mut vars = launcher_environment(&opt.launcher)?;
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
    ] {
        vars.insert(key.into(), value.into());
    }
    headless::configure(&mut vars);
    let runtime = PathBuf::from(
        vars.get("XDG_RUNTIME_DIR")
            .ok_or("Private runtime missing")?,
    );
    Ok((vars, runtime))
}
