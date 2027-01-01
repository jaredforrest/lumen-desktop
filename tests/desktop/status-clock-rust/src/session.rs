use super::*;
#[path = "../../fixture-support/controls/options.rs"]
mod arguments;

pub(super) fn options() -> Result<Options> {
    arguments::options("Unknown status-clock fixture option")
}
#[path = "../../fixture-support/controls/isolated.rs"]
mod isolated;

pub(super) fn private_session(opt: &Options) -> Result<()> {
    isolated::private_session("status")?;
    require(!opt.output.as_os_str().is_empty(), "Output missing")
}
