use super::*;

#[path = "../../fixture-support/group_cleanup.rs"]
mod group_cleanup;

impl Drop for Children {
    fn drop(&mut self) {
        group_cleanup::stop(&mut self.0, Duration::from_secs(3));
    }
}
