use super::*;
#[path = "../../fixture-support/controls/appearance.rs"]
mod appearance;
#[path = "../../fixture-support/controls/headless.rs"]
mod headless;
#[path = "../../fixture-support/controls/settings.rs"]
mod settings;

pub(super) fn setup(opt: Options) -> Result<Driver> {
    let (mut vars, runtime) = environment(&opt)?;
    vars.insert("WLR_HEADLESS_OUTPUTS".into(), "2".into());
    appearance::install(&opt, &mut vars, json!({}))?;
    let package = settings::install(&opt, &mut vars, "share/lumen-widget-visibility-fixture")?;
    let bin = calendar(&opt, &mut vars, &package)?;
    preferences(&mut vars, bin)?;
    launch::launch_config(opt, vars, runtime, package)
}
#[path = "../../fixture-support/controls/render.rs"]
mod render;
#[path = "../../fixture-support/controls/launch.rs"]
mod launch;
use super::widgets::*;
use render::environment;
