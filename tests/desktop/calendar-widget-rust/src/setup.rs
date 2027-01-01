use super::*;
#[path = "../../fixture-support/controls/appearance.rs"]
mod appearance;
#[path = "../../fixture-support/controls/headless.rs"]
mod headless;
#[path = "../../fixture-support/controls/settings.rs"]
mod settings;

#[path = "../../fixture-support/controls/render.rs"]
mod render;
use render::environment;
#[path = "../../fixture-support/controls/launch.rs"]
mod launch;

#[path = "../../fixture-support/widgets/calendar_install.rs"]
mod install;
pub(super) fn setup(opt: Options) -> Result<Driver> {
    let (mut vars, runtime) = environment(&opt)?;
    appearance::install(&opt, &mut vars, json!({}))?;
    let package = settings::install(&opt, &mut vars, "share/lumen-calendar-widget-fixture")?;
    install::mirror(&opt, &vars, &package)?;
    let bin = install::provider(&opt, &mut vars)?;
    install::prepend(&mut vars, &bin)?;
    launch::launch_config(opt, vars, runtime, package)
}
