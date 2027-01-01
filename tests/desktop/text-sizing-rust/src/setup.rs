use super::*;
#[path = "../../fixture-support/controls/appearance.rs"]
mod appearance;
#[path = "../../fixture-support/controls/headless.rs"]
mod headless;

#[path = "../../fixture-support/widgets/environment.rs"]
mod environment;
use environment::environment;

pub(super) fn setup(opt: Options) -> Result<Driver> {
    let (mut vars, runtime) = environment(&opt)?;
    appearance::install(&opt, &mut vars, json!({"textScale":1.5}))?;
    let package = env::current_exe()?
        .parent()
        .ok_or("Executable parent missing")?
        .parent()
        .ok_or("Executable root missing")?
        .join("share/lumen-text-sizing-fixture");
    environment::launch_config(opt, vars, runtime, package)
}
