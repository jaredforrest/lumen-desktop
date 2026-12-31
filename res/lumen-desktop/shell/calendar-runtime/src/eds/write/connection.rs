use super::{
    CString, Object, TimedCall, WriteClient, discover, e_cal_client_connect_sync,
    e_client_is_online, e_client_is_readonly, e_source_registry_check_enabled,
    e_source_registry_new_sync, e_source_registry_ref_source, fixed_error, ptr,
};
impl WriteClient {
    pub fn connect(uid: &str) -> Result<Self, String> {
        let discovery = discover()?;
        if !discovery["calendars"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["id"].as_str() == Some(uid)))
        {
            return Err("This Google calendar was disconnected. Reopen the calendar.".into());
        }
        let uid = CString::new(uid).map_err(|_| "Invalid calendar source")?;
        // SAFETY: EDS constructors return full object references; each call is
        // cancellable and all temporary references are dropped after connect.
        unsafe {
            let mut error = ptr::null_mut();
            let timed = TimedCall::new();
            let registry = Object(e_source_registry_new_sync(timed.ptr(), &mut error));
            drop(timed);
            if registry.0.is_null() {
                return Err(fixed_error("edit-registry", error));
            }
            let source = Object(e_source_registry_ref_source(registry.0, uid.as_ptr()));
            if source.0.is_null() || e_source_registry_check_enabled(registry.0, source.0) == 0 {
                return Err("This Google calendar was disconnected. Reopen the calendar.".into());
            }
            error = ptr::null_mut();
            let timed = TimedCall::new();
            let client = Object(e_cal_client_connect_sync(
                source.0,
                0,
                5,
                timed.ptr(),
                &mut error,
            ));
            drop(timed);
            if client.0.is_null() {
                return Err(fixed_error("edit-connect", error));
            }
            if e_client_is_online(client.0) == 0 || e_client_is_readonly(client.0) != 0 {
                return Err("Connect to the network and choose a writable Google calendar.".into());
            }
            Ok(Self { client })
        }
    }
}
