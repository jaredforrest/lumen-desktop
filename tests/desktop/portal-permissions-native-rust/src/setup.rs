use super::*;
#[path = "../../fixture-support/controls/appearance.rs"]
mod appearance;
#[path = "../../fixture-support/controls/asset_tree.rs"]
mod asset_tree;
#[path = "../../fixture-support/controls/headless.rs"]
mod headless;
use asset_tree::copy_tree;

pub(super) fn setup(opt: Options) -> Result<Driver> {
    let (mut vars, runtime) = environment(&opt)?;
    appearance::install(&opt, &mut vars, json!({}))?;
    let package = env::current_exe()?
        .parent()
        .ok_or("Executable parent missing")?
        .parent()
        .ok_or("Executable root missing")?
        .join("share/lumen-portal-permissions-native-fixture");
    launch::launch_config(opt, vars, runtime, package)
}
#[path = "../../fixture-support/controls/launch.rs"]
mod launch;
#[path = "../../fixture-support/controls/render.rs"]
mod render;
use render::environment;
