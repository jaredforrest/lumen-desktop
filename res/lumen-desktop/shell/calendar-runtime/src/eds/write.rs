use super::{
    CString, Object, TimedCall, c_int, discover, e_cal_client_connect_sync,
    e_cal_client_create_object_sync, e_cal_client_get_object_sync, e_cal_client_modify_object_sync,
    e_cal_client_remove_object_sync, e_client_is_online, e_client_is_readonly,
    e_client_refresh_sync, e_source_registry_check_enabled, e_source_registry_new_sync,
    e_source_registry_ref_source, fixed_error, g_error_free, i_cal_component_as_ical_string,
    i_cal_component_new_from_string, owned_string, ptr, select_event_text,
};
const CONFLICT_FAIL_NO_ITIP: c_int = (1 << 0) | (1 << 4);
const MODIFY_THIS: c_int = 1;
const MODIFY_ALL: c_int = 7;

/// Native write connection. Every operation still requires an explicit,
/// separately verified caller request; constructing this never changes data.
pub struct WriteClient {
    client: Object,
}
mod connection;
impl WriteClient {
    pub fn current(&self, uid: &str, rid: &str) -> Result<String, String> {
        let uid = CString::new(uid).map_err(|_| "Invalid event identity")?;
        let rid = if rid.is_empty() {
            None
        } else {
            Some(CString::new(rid).map_err(|_| "Invalid event identity")?)
        };
        // SAFETY: EDS owns returned ICalComponent until Object drops it.
        unsafe {
            let mut error = ptr::null_mut();
            let timed = TimedCall::new();
            let refreshed = e_client_refresh_sync(self.client.0, timed.ptr(), &mut error);
            drop(timed);
            if refreshed == 0 {
                return Err(fixed_error("edit-refresh", error));
            }
            let mut component = ptr::null_mut();
            error = ptr::null_mut();
            let timed = TimedCall::new();
            let found = e_cal_client_get_object_sync(
                self.client.0,
                uid.as_ptr(),
                rid.as_ref().map_or(ptr::null(), |value| value.as_ptr()),
                &mut component,
                timed.ptr(),
                &mut error,
            );
            drop(timed);
            let component = Object(component);
            if found == 0 || component.0.is_null() {
                if !error.is_null() {
                    g_error_free(error);
                }
                return Err("This event no longer exists. Sync the calendar.".into());
            }
            let raw = owned_string(i_cal_component_as_ical_string(component.0))
                .ok_or_else(|| "This event no longer exists. Sync the calendar.".to_owned())?;
            select_event_text(
                &raw,
                uid.as_c_str().to_str().unwrap_or(""),
                rid.as_ref()
                    .and_then(|value| value.as_c_str().to_str().ok())
                    .unwrap_or(""),
            )
        }
    }

    pub fn create(&self, ical: &str) -> Result<String, String> {
        let ical = CString::new(ical)
            .map_err(|_| "The event could not be created. Sync before retrying.")?;
        // SAFETY: libical owns the parsed GObject reference until Object drops.
        unsafe {
            let component = Object(i_cal_component_new_from_string(ical.as_ptr()));
            if component.0.is_null() {
                return Err("The event could not be created. Sync before retrying.".into());
            }
            let mut out_uid = ptr::null_mut();
            let mut error = ptr::null_mut();
            let timed = TimedCall::new();
            let saved = e_cal_client_create_object_sync(
                self.client.0,
                component.0,
                CONFLICT_FAIL_NO_ITIP,
                &mut out_uid,
                timed.ptr(),
                &mut error,
            );
            drop(timed);
            let returned = owned_string(out_uid).unwrap_or_default();
            if saved == 0 {
                if !error.is_null() {
                    g_error_free(error);
                }
                return Err("The event could not be created. Sync before retrying.".into());
            }
            Ok(returned)
        }
    }

    pub fn update(&self, ical: &str, recurring: bool) -> Result<(), String> {
        let ical = CString::new(ical).map_err(
            |_| "The event changed elsewhere or could not be saved. Sync before retrying.",
        )?;
        // SAFETY: libical owns the parsed GObject reference until Object drops.
        unsafe {
            let component = Object(i_cal_component_new_from_string(ical.as_ptr()));
            if component.0.is_null() {
                return Err(
                    "The event changed elsewhere or could not be saved. Sync before retrying."
                        .into(),
                );
            }
            let mut error = ptr::null_mut();
            let timed = TimedCall::new();
            let saved = e_cal_client_modify_object_sync(
                self.client.0,
                component.0,
                if recurring { MODIFY_THIS } else { MODIFY_ALL },
                CONFLICT_FAIL_NO_ITIP,
                timed.ptr(),
                &mut error,
            );
            drop(timed);
            if saved == 0 {
                if !error.is_null() {
                    g_error_free(error);
                }
                return Err(
                    "The event changed elsewhere or could not be saved. Sync before retrying."
                        .into(),
                );
            }
            Ok(())
        }
    }

    pub fn delete(&self, uid: &str, rid: &str) -> Result<(), String> {
        let uid = CString::new(uid).map_err(|_| "Invalid event identity")?;
        let rid = if rid.is_empty() {
            None
        } else {
            Some(CString::new(rid).map_err(|_| "Invalid event identity")?)
        };
        // SAFETY: EDS only borrows these input strings during the sync call.
        unsafe {
            let mut error = ptr::null_mut();
            let timed = TimedCall::new();
            let deleted = e_cal_client_remove_object_sync(
                self.client.0,
                uid.as_ptr(),
                rid.as_ref().map_or(ptr::null(), |value| value.as_ptr()),
                if rid.is_some() {
                    MODIFY_THIS
                } else {
                    MODIFY_ALL
                },
                CONFLICT_FAIL_NO_ITIP,
                timed.ptr(),
                &mut error,
            );
            drop(timed);
            if deleted == 0 {
                if !error.is_null() {
                    g_error_free(error);
                }
                return Err(
                    "The event changed elsewhere or could not be deleted. Sync before retrying."
                        .into(),
                );
            }
            Ok(())
        }
    }
}
