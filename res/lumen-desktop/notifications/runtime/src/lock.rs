//! Notification preview visibility policy on top of shared compositor lock facts.
#[path = "../../../runtime-support/lock.rs"]
mod authority;
pub use authority::LockAuthority;
use serde_json::Value;
#[cfg(test)]
use serde_json::json;

pub fn previews_allowed(preview:&str,facts:&Value,host_locked:bool) -> bool {
    if preview=="never" || facts["known"]!=true { return false; }
    if facts["locked"]==false { matches!(preview,"always" | "when_unlocked") }
    else { preview=="always" && host_locked }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_visibility_fails_closed() {
        assert!(!previews_allowed("always",&json!({"known":false,"locked":false}),false));
        assert!(!previews_allowed("when_unlocked",&json!({"known":true,"locked":true}),false));
        assert!(previews_allowed("when_unlocked",&json!({"known":true,"locked":false}),false));
    }
}
