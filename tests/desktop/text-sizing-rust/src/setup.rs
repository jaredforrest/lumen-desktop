use super::*;
#[path = "../../fixture-support/controls/appearance.rs"]
mod appearance;
#[path = "../../fixture-support/controls/headless.rs"]
mod headless;

#[path = "../../fixture-support/controls/render.rs"]
mod render;
use render::environment;
#[path = "../../fixture-support/controls/launch.rs"]
mod launch;

pub(super) fn setup(opt: Options) -> Result<Driver> {
    let (mut vars, runtime) = environment(&opt)?;
    appearance::install(&opt, &mut vars, json!({"textScale":1.5}))?;
    let package = env::current_exe()?
        .parent()
        .ok_or("Executable parent missing")?
        .parent()
        .ok_or("Executable root missing")?
        .join("share/lumen-text-sizing-fixture");
    launch::launch_config(opt, vars, runtime, package)
}
