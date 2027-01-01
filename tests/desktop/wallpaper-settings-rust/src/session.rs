use super::*;
#[path = "../../fixture-support/controls/options.rs"]
mod arguments;

pub(super) fn options() -> Result<Options> {
    arguments::options("Unknown wallpaper-settings fixture option")
}
#[path = "../../fixture-support/controls/isolated.rs"]
mod isolated;

pub(super) fn private_session() -> Result<()> {
    isolated::private_session("wallpaper")
}
