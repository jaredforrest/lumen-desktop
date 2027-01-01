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
    let package = settings::install(&opt, &mut vars, "share/lumen-input-settings-fixture")?;
    launch::launch_config(opt, vars, runtime, package)
}
#[path = "../../fixture-support/controls/launch.rs"]
mod launch;
fn environment(opt: &Options) -> Result<(Environment, PathBuf)> {
    let mut vars = launcher_environment(&opt.launcher)?;
    for (key, value) in [("WLR_BACKENDS", "headless"), ("WLR_RENDERER", "pixman")] {
        vars.insert(key.into(), value.into());
    }
    headless::configure(&mut vars);
    let runtime = PathBuf::from(
        vars.get("XDG_RUNTIME_DIR")
            .ok_or("Private runtime missing")?,
    );
    Ok((vars, runtime))
}
