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
    let (mut vars, runtime) = environment(&opt)?;
    appearance::install(&opt, &mut vars, json!({}))?;
    let package = settings::install(&opt, &mut vars, "share/lumen-screen-saver-fixture")?;
    launch::launch_config(opt, vars, runtime, package)
}
#[path = "../../fixture-support/controls/launch.rs"]
mod launch;
#[path = "../../fixture-support/controls/render.rs"]
mod render;
use render::environment;
