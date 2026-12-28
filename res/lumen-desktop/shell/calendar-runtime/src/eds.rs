//! Narrow native GOA/EDS discovery boundary. It reads no credentials or tokens.
use chrono::{Datelike, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAX_EVENTS: usize = 10_000;
const MAX_RESPONSE: usize = 8 * 1024 * 1024;

#[repr(C)]
struct GList {
    data: *mut c_void,
    next: *mut GList,
    prev: *mut GList,
}

#[repr(C)]
struct GSList {
    data: *mut c_void,
    next: *mut GSList,
}

#[repr(C)]
struct GError {
    domain: u32,
    code: c_int,
    message: *mut c_char,
}

unsafe extern "C" {
    fn goa_client_new_sync(cancellable: *mut c_void, error: *mut *mut c_void) -> *mut c_void;
    fn goa_client_get_accounts(client: *mut c_void) -> *mut GList;
    fn goa_object_get_account(object: *mut c_void) -> *mut c_void;
    fn goa_account_get_provider_type(account: *mut c_void) -> *const c_char;
    fn goa_account_get_id(account: *mut c_void) -> *const c_char;
    fn goa_account_get_calendar_disabled(account: *mut c_void) -> c_int;
    fn goa_account_get_attention_needed(account: *mut c_void) -> c_int;

    fn e_source_registry_new_sync(cancellable: *mut c_void, error: *mut *mut c_void)
    -> *mut c_void;
    fn e_source_registry_list_sources(
        registry: *mut c_void,
        extension: *const c_char,
    ) -> *mut GList;
    fn e_source_registry_find_extension(
        registry: *mut c_void,
        source: *mut c_void,
        extension: *const c_char,
    ) -> *mut c_void;
    fn e_source_registry_check_enabled(registry: *mut c_void, source: *mut c_void) -> c_int;
    fn e_source_registry_ref_source(registry: *mut c_void, uid: *const c_char) -> *mut c_void;
    fn e_source_get_extension(source: *mut c_void, extension: *const c_char) -> *mut c_void;
    fn e_source_goa_get_account_id(extension: *mut c_void) -> *const c_char;
    fn e_source_get_uid(source: *mut c_void) -> *const c_char;
    fn e_source_get_display_name(source: *mut c_void) -> *const c_char;
    #[cfg(feature = "color")]
    fn e_source_selectable_get_color(extension: *mut c_void) -> *const c_char;
    fn e_cal_client_connect_sync(
        source: *mut c_void,
        source_type: c_int,
        wait_seconds: u32,
        cancellable: *mut c_void,
        error: *mut *mut c_void,
    ) -> *mut c_void;
    fn e_cal_client_get_object_list_sync(
        client: *mut c_void,
        query: *const c_char,
        components: *mut *mut GSList,
        cancellable: *mut c_void,
        error: *mut *mut c_void,
    ) -> c_int;
    fn e_cal_client_get_objects_for_uid_sync(
        client: *mut c_void,
        uid: *const c_char,
        components: *mut *mut GSList,
        cancellable: *mut c_void,
        error: *mut *mut c_void,
    ) -> c_int;
    fn e_cal_client_get_component_as_string(
        client: *mut c_void,
        component: *mut c_void,
    ) -> *mut c_char;
    fn e_cal_client_get_object_sync(
        client: *mut c_void,
        uid: *const c_char,
        rid: *const c_char,
        component: *mut *mut c_void,
        cancellable: *mut c_void,
        error: *mut *mut c_void,
    ) -> c_int;
    fn e_cal_client_create_object_sync(
        client: *mut c_void,
        component: *mut c_void,
        flags: c_int,
        out_uid: *mut *mut c_char,
        cancellable: *mut c_void,
        error: *mut *mut c_void,
    ) -> c_int;
    fn e_cal_client_modify_object_sync(
        client: *mut c_void,
        component: *mut c_void,
        mode: c_int,
        flags: c_int,
        cancellable: *mut c_void,
        error: *mut *mut c_void,
    ) -> c_int;
    fn e_cal_client_remove_object_sync(
        client: *mut c_void,
        uid: *const c_char,
        rid: *const c_char,
        mode: c_int,
        flags: c_int,
        cancellable: *mut c_void,
        error: *mut *mut c_void,
    ) -> c_int;
    fn i_cal_component_new_from_string(text: *const c_char) -> *mut c_void;
    fn e_cal_component_get_icalcomponent(component: *mut c_void) -> *mut c_void;
    fn e_client_util_free_object_slist(list: *mut GSList);
    fn e_client_is_online(client: *mut c_void) -> c_int;
    fn e_client_is_readonly(client: *mut c_void) -> c_int;
    fn e_client_refresh_sync(
        client: *mut c_void,
        cancellable: *mut c_void,
        error: *mut *mut c_void,
    ) -> c_int;
    fn i_cal_component_as_ical_string(component: *mut c_void) -> *mut c_char;

    fn g_object_unref(object: *mut c_void);
    fn g_list_free_full(list: *mut GList, free_func: Option<unsafe extern "C" fn(*mut c_void)>);
    fn g_error_free(error: *mut c_void);
    fn g_quark_to_string(quark: u32) -> *const c_char;
    fn g_free(memory: *mut c_void);
    fn g_cancellable_new() -> *mut c_void;
    fn g_cancellable_cancel(cancellable: *mut c_void);
}

mod components;
mod discovery;
mod errors;
mod fetch;
mod identity;
mod native;
mod write;
use discovery::discover_with_deadline;
pub use discovery::{discover, preserve_access_roles};
pub(crate) use errors::FetchError;
use errors::{fetch_error, fixed_error};
pub(crate) use fetch::fetch;
pub use fetch::load;
pub(crate) use identity::{select_event_text, series_identity};
use native::{Object, ObjectList, TimedCall, owned_string, string};
pub use write::WriteClient;
#[cfg(test)]
mod tests;
