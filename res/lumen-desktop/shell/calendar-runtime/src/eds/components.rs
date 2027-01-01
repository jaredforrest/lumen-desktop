use super::{
    BTreeSet, CString, FetchError, Instant, MAX_EVENTS, MAX_RESPONSE, Object, ObjectList,
    TimedCall, Value, c_void, e_cal_client_get_component_as_string,
    e_cal_client_get_objects_for_uid_sync, e_cal_component_get_icalcomponent, fetch_error,
    i_cal_component_as_ical_string, json, owned_string, ptr, series_identity,
};

#[derive(Default)]
struct CalendarEntries {
    entries: Vec<Value>,
    seen: BTreeSet<(String, String)>,
    size: usize,
}

fn append_component(
    client: *mut c_void,
    component: *mut c_void,
    cache: &mut CalendarEntries,
) -> Result<(), String> {
    // SAFETY: Both pointers are live objects owned by the caller's EDS lists.
    let (raw, ical) = unsafe {
        let raw = owned_string(i_cal_component_as_ical_string(component));
        let ical = owned_string(e_cal_client_get_component_as_string(client, component));
        (raw, ical)
    };
    let (Some(raw), Some(ical)) = (raw, ical) else {
        return Err("The calendar service returned too many or unreadable events.".into());
    };
    let Some((uid, rid, _)) = series_identity(&raw) else {
        return Err("The calendar service returned too many or unreadable events.".into());
    };
    if !cache.seen.insert((uid, rid)) {
        return Ok(());
    }
    cache.size = cache.size.saturating_add(raw.len()).saturating_add(ical.len());
    if cache.size > MAX_RESPONSE || cache.entries.len() >= MAX_EVENTS {
        return Err(
            "This calendar exceeds the supported cache size. Previous events were kept.".into(),
        );
    }
    cache.entries.push(json!({"raw":raw,"ical":ical}));
    Ok(())
}

fn read_series(
    client: &Object,
    event_uid: String,
    deadline: Option<Instant>,
    cache: &mut CalendarEntries,
) -> Result<(), FetchError> {
    // SAFETY: The series list owns each object until conversion completes.
    unsafe {
        let event_uid = CString::new(event_uid).map_err(|_| "Invalid calendar event identity")?;
        let mut series = ptr::null_mut();
        let mut error = ptr::null_mut();
        let timed = TimedCall::bounded(deadline)?;
        let loaded = e_cal_client_get_objects_for_uid_sync(
            client.0,
            event_uid.as_ptr(),
            &mut series,
            timed.ptr(),
            &mut error,
        );
        drop(timed);
        if loaded == 0 {
            return Err(fetch_error("recurrence-query", error));
        }
        let series = ObjectList(series);
        let mut item = series.0;
        while !item.is_null() {
            let inner = e_cal_component_get_icalcomponent((*item).data);
            if inner.is_null() {
                return Err("A recurring event could not be read completely. The previous download was kept.".into());
            }
            append_component(client.0, inner, cache)?;
            item = (*item).next;
        }
        Ok(())
    }
}

pub(super) fn collect(
    client: &Object,
    base: &ObjectList,
    deadline: Option<Instant>,
) -> Result<Vec<Value>, FetchError> {
    // SAFETY: The borrowed list holds the returned components throughout iteration.
    unsafe {
        let mut cache = CalendarEntries::default();
        let mut fetched = BTreeSet::new();
        let mut cursor = base.0;
        let mut scanned = 0;
        while !cursor.is_null() {
            scanned += 1;
            if scanned > MAX_EVENTS || cache.entries.len() >= MAX_EVENTS {
                return Err("The calendar service returned too many or unreadable events.".into());
            }
            let component = (*cursor).data;
            let raw = owned_string(i_cal_component_as_ical_string(component))
                .ok_or("The calendar service returned too many or unreadable events.")?;
            let (event_uid, _, recurring) = series_identity(&raw)
                .ok_or("The calendar service returned too many or unreadable events.")?;
            if recurring && fetched.insert(event_uid.clone()) {
                read_series(client, event_uid, deadline, &mut cache)?;
            } else if !recurring {
                append_component(client.0, component, &mut cache)?;
            }
            cursor = (*cursor).next;
        }
        Ok(cache.entries)
    }
}
