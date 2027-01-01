use super::{Result, Value};
pub(super) fn boot_time_ms() -> u64 {
    let mut stamp = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: The boottime query borrows a writable timespec only for this call.
    unsafe {
        libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut stamp);
    }
    stamp.tv_sec as u64 * 1000 + stamp.tv_nsec as u64 / 1_000_000
}
pub(super) fn authority(data: &Value, instance: &str) -> Result<()> {
    if data.get("instance").is_some() || data.get("expires").is_some() {
        let until = data["expires"]
            .as_u64()
            .ok_or("Expired notification command authority")?;
        let now = boot_time_ms();
        if data["instance"] != instance
            || until == 0
            || until > 9_007_199_254_740_991
            || until <= now
            || until > now + 1000
        {
            return Err("Expired notification command authority".into());
        }
    }
    let action = data["action"]
        .as_str()
        .ok_or("Unknown notification command")?;
    if ![
        "hold", "dnd", "focus", "policy", "seen", "dismiss", "clear", "hide", "invoke",
    ]
    .contains(&action)
    {
        return Err("Unknown notification command".into());
    }
    if data.get("enabled").is_some_and(|value| !value.is_boolean()) {
        return Err("Notification enabled state must be boolean".into());
    }
    if data
        .get("id")
        .is_some_and(|value| value.as_u64().is_none_or(|id| id > u32::MAX as u64))
    {
        return Err("Invalid notification identity".into());
    }
    Ok(())
}
