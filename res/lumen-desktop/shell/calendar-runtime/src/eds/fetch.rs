use super::{
    CString, Datelike, FetchError, Instant, MAX_RESPONSE, NaiveDate, NaiveTime, Object, ObjectList,
    TimeZone, TimedCall, Tz, Utc, Value, discover_with_deadline, e_cal_client_connect_sync,
    e_cal_client_get_object_list_sync, e_client_is_online, e_client_is_readonly,
    e_client_refresh_sync, e_source_registry_check_enabled, e_source_registry_new_sync,
    e_source_registry_ref_source, fetch_error, json, ptr,
};
/// Fetch a bounded month from EDS. The caller is responsible for caching and
/// generation checks before publishing the result.
pub fn load(uid: &str, month: NaiveDate, tz: Tz, refresh_remote: bool) -> Result<Value, String> {
    fetch(uid, month, tz, refresh_remote, None).map_err(FetchError::message)
}

fn verify(uid: &str, deadline: Option<Instant>) -> Result<(), FetchError> {
    if uid.is_empty() || uid.len() > 512 || !uid.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("This Google calendar was disconnected. Reopen the calendar.".into());
    }
    let discovery = discover_with_deadline(deadline)?;
    if !discovery["calendars"].as_array().is_some_and(|calendars| {
        calendars
            .iter()
            .any(|calendar| calendar["id"].as_str() == Some(uid))
    }) {
        return Err("This Google calendar was disconnected. Reopen the calendar.".into());
    }
    Ok(())
}
fn month_query(month: NaiveDate, tz: Tz) -> Result<CString, FetchError> {
    let next = if month.month() == 12 {
        NaiveDate::from_ymd_opt(month.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(month.year(), month.month() + 1, 1)
    }
    .ok_or("Invalid calendar month")?;
    let lo = tz
        .from_local_datetime(&month.and_time(NaiveTime::MIN))
        .earliest()
        .ok_or("Invalid calendar month")?
        .with_timezone(&Utc);
    let hi = tz
        .from_local_datetime(&next.and_time(NaiveTime::MIN))
        .earliest()
        .ok_or("Invalid calendar month")?
        .with_timezone(&Utc);
    let query = CString::new(format!(
        "(or (occur-in-time-range? (make-time \"{}\") (make-time \"{}\")) (has-recurrences?))",
        lo.format("%Y%m%dT%H%M%SZ"),
        hi.format("%Y%m%dT%H%M%SZ")
    ))
    .unwrap();
    Ok(query)
}

fn connect(uid: &str, deadline: Option<Instant>) -> Result<(Object, Object, Object), FetchError> {
    let uid = CString::new(uid).map_err(|_| "Invalid calendar source")?;
    // SAFETY: EDS returns owned GObject and GSList references. Every returned
    // list is released after its components have been converted to Rust data.
    unsafe {
        let mut error = ptr::null_mut();
        let timed = TimedCall::bounded(deadline)?;
        let registry = Object(e_source_registry_new_sync(timed.ptr(), &mut error));
        drop(timed);
        if registry.0.is_null() {
            return Err(fetch_error("calendar-registry", error));
        }
        let source = Object(e_source_registry_ref_source(registry.0, uid.as_ptr()));
        if source.0.is_null() || e_source_registry_check_enabled(registry.0, source.0) == 0 {
            return Err("This Google calendar was disconnected. Reopen the calendar.".into());
        }
        error = ptr::null_mut();
        let timed = TimedCall::bounded(deadline)?;
        let client = Object(e_cal_client_connect_sync(
            source.0,
            0,
            5,
            timed.ptr(),
            &mut error,
        ));
        drop(timed);
        if client.0.is_null() {
            return Err(fetch_error("calendar-connect", error));
        }
        Ok((registry, source, client))
    }
}

fn refresh(client: &Object, deadline: Option<Instant>) -> Result<(), FetchError> {
    // SAFETY: The checked client and timed cancellable are live during the call.
    unsafe {
        let mut error = ptr::null_mut();
        let timed = TimedCall::bounded(deadline)?;
        let refreshed = e_client_refresh_sync(client.0, timed.ptr(), &mut error);
        drop(timed);
        if refreshed == 0 {
            // Some sources do not support explicit refresh. Keep reading
            // those sources, but never report a known outage as success.
            let failure = fetch_error("calendar-refresh", error);
            if matches!(failure, FetchError::Temporary | FetchError::Authentication) {
                return Err(failure);
            }
        }
        Ok(())
    }
}

fn lookup(
    client: &Object,
    query: &CString,
    deadline: Option<Instant>,
) -> Result<ObjectList, FetchError> {
    // SAFETY: EDS returns a full list of component references, owned by ObjectList.
    unsafe {
        let mut base = ptr::null_mut();
        let mut error = ptr::null_mut();
        let timed = TimedCall::bounded(deadline)?;
        let loaded = e_cal_client_get_object_list_sync(
            client.0,
            query.as_ptr(),
            &mut base,
            timed.ptr(),
            &mut error,
        );
        drop(timed);
        if loaded == 0 {
            return Err(fetch_error("calendar-query", error));
        }
        Ok(ObjectList(base))
    }
}

pub(crate) fn fetch(
    uid: &str,
    month: NaiveDate,
    tz: Tz,
    refresh_remote: bool,
    deadline: Option<Instant>,
) -> Result<Value, FetchError> {
    verify(uid, deadline)?;
    let query = month_query(month, tz)?;
    let (_registry, _source, client) = connect(uid, deadline)?;
    // SAFETY: connect returned a live client, retained throughout all queries.
    unsafe {
        let online = e_client_is_online(client.0) != 0;
        if refresh_remote && online {
            refresh(&client, deadline)?;
        }
        let base = lookup(&client, &query, deadline)?;
        let entries = super::components::collect(&client, &base, deadline)?;
        let result = json!({"events":entries,"accessRole":if e_client_is_readonly(client.0)!=0 {"reader"}
                else {"writer"},"online":online});
        if serde_json::to_vec(&result).is_ok_and(|bytes| bytes.len() > MAX_RESPONSE) {
            return Err(
                "This calendar exceeds the supported cache size. Previous events were kept.".into(),
            );
        }
        Ok(result)
    }
}
