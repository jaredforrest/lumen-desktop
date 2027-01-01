use super::*;

#[path = "../../fixture-support/controls/isolated.rs"]
mod isolated;

pub(super) fn private_session() -> Result<()> {
    isolated::private_session("calendar-widget")
}

#[path = "../../fixture-support/controls/child_group.rs"]
mod child_group;

impl Drop for Managed {
    fn drop(&mut self) {
        child_group::stop(&mut self.0, Duration::from_secs(4));
    }
}
