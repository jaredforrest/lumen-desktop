#[cfg(feature = "color")]
use super::e_source_selectable_get_color;
use super::{
    BTreeMap, BTreeSet, FetchError, Instant, Object, TimedCall, Value, c_void,
    e_source_get_display_name, e_source_get_extension, e_source_get_uid,
    e_source_goa_get_account_id, e_source_registry_check_enabled, e_source_registry_find_extension,
    e_source_registry_list_sources, e_source_registry_new_sync,
    fetch_error, g_list_free_full, g_object_unref, goa_account_get_attention_needed,
    goa_account_get_calendar_disabled, goa_account_get_id, goa_account_get_provider_type,
    goa_client_get_accounts, goa_client_new_sync, goa_object_get_account, json, ptr, string,
};
/// Return the same account/calendar summary shape as the Python discovery path.
/// This function does not fetch event data or inspect authentication material.
pub fn discover() -> Result<Value, String> {
    discover_with_deadline(None).map_err(FetchError::message)
}

fn account_summary(goa: &Object) -> (Vec<Value>, BTreeSet<String>) {
    // SAFETY: The live client returns a full list of GOA account objects.
    unsafe {
        let mut accounts = Vec::new();
        let mut account_ids = BTreeSet::new();
        let objects = goa_client_get_accounts(goa.0);
        let mut cursor = objects;
        while !cursor.is_null() {
            let account = Object(goa_object_get_account((*cursor).data));
            if !account.0.is_null()
                && string(goa_account_get_provider_type(account.0)) == "google"
                && goa_account_get_calendar_disabled(account.0) == 0
            {
                let id = string(goa_account_get_id(account.0));
                if !id.is_empty() && account_ids.insert(id.clone()) {
                    accounts.push(json!({"id":id,"attentionNeeded":goa_account_get_attention_needed(account.0)!=0}));
                }
            }
            cursor = (*cursor).next;
        }
        g_list_free_full(objects, Some(g_object_unref));
        (accounts, account_ids)
    }
}

unsafe fn calendar_info(source: *mut c_void, account_id: &str) -> Value {
    // SAFETY: The source remains in the registry list throughout this call.
    unsafe {
        let calendar = json!({
            "id":string(e_source_get_uid(source)),
            "name":string(e_source_get_display_name(source)),
            "accountId":account_id,"accessRole":"unknown"
        });
        #[cfg(feature = "color")]
        let calendar = {
            let mut calendar = calendar;
            let selectable = e_source_get_extension(source, c"Calendar".as_ptr());
            let color = if selectable.is_null() {
                String::new()
            } else {
                bounded_color(&string(e_source_selectable_get_color(selectable)))
            };
            calendar["color"] = json!(color);
            calendar
        };
        calendar
    }
}

unsafe fn connected_calendar(
    registry: &Object,
    source: *mut c_void,
    account_ids: &BTreeSet<String>,
    seen_accounts: &mut BTreeSet<String>,
) -> Option<Value> {
    // SAFETY: Both the registry and its source list are held by the caller.
    unsafe {
        let ancestor = Object(e_source_registry_find_extension(
            registry.0,
            source,
            c"GNOME Online Accounts".as_ptr(),
        ));
        if ancestor.0.is_null() {
            return None;
        }
        let extension = e_source_get_extension(ancestor.0, c"GNOME Online Accounts".as_ptr());
        if extension.is_null() {
            return None;
        }
        let account_id = string(e_source_goa_get_account_id(extension));
        if !account_ids.contains(&account_id) {
            return None;
        }
        seen_accounts.insert(account_id.clone());
        if e_source_registry_check_enabled(registry.0, source) == 0 {
            return None;
        }
        Some(calendar_info(source, &account_id))
    }
}
pub(super) fn discover_with_deadline(deadline: Option<Instant>) -> Result<Value, FetchError> {
    // SAFETY: The declarations in eds mirror the installed GOA/EDS C headers.
    // GObject and GList ownership is released at the end of each scope.
    unsafe {
        let mut error = ptr::null_mut();
        let timed = TimedCall::bounded(deadline)?;
        let goa = Object(goa_client_new_sync(timed.ptr(), &mut error));
        drop(timed);
        if goa.0.is_null() {
            return Err(fetch_error("account-discovery", error));
        }
        let (accounts, account_ids) = account_summary(&goa);
        error = ptr::null_mut();
        let timed = TimedCall::bounded(deadline)?;
        let registry = Object(e_source_registry_new_sync(timed.ptr(), &mut error));
        drop(timed);
        if registry.0.is_null() {
            return Err(fetch_error("source-discovery", error));
        }
        let mut calendars = Vec::new();
        let mut seen_accounts = BTreeSet::new();
        let sources = e_source_registry_list_sources(registry.0, c"Calendar".as_ptr());
        let mut cursor = sources;
        while !cursor.is_null() {
            let source = (*cursor).data;
            if let Some(calendar) =
                connected_calendar(&registry, source, &account_ids, &mut seen_accounts)
            {
                calendars.push(calendar);
            }
            cursor = (*cursor).next;
            if calendars.len() > 250 {
                g_list_free_full(sources, Some(g_object_unref));
                return Err("Too many calendars are connected for this desktop view.".into());
            }
        }
        g_list_free_full(sources, Some(g_object_unref));
        Ok(json!({"accounts":accounts,"calendars":calendars,
            "pendingDiscovery":account_ids.iter().any(|id|!seen_accounts.contains(id))}))
    }
}
#[cfg(feature = "color")]
pub(super) fn bounded_color(raw: &str) -> String {
    if (raw.len() == 7 || raw.len() == 9)
        && raw.starts_with('#')
        && raw[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        raw[..7].to_owned()
    } else {
        String::new()
    }
}

/// Retain access roles for unchanged source/account pairs in a saved manifest.
pub fn preserve_access_roles(previous: &Value, current: &mut Value) {
    let old: BTreeMap<(&str, &str), &str> = previous["calendars"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            Some((
                (item["accountId"].as_str()?, item["id"].as_str()?),
                item["accessRole"].as_str()?,
            ))
        })
        .collect();
    if let Some(calendars) = current["calendars"].as_array_mut() {
        for item in calendars {
            if let (Some(account), Some(id)) = (item["accountId"].as_str(), item["id"].as_str()) {
                if let Some(role) = old.get(&(account, id)) {
                    item["accessRole"] = json!(role);
                }
            }
        }
    }
}
