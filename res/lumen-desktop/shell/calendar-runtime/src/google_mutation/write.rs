use super::{Backend, Tz, Value, google_cache, google_edit, google_events};
pub(super) fn writable_calendar<'a>(
    manifest: &Value,
    request: &'a Value,
) -> Result<&'a str, String> {
    let generation = google_cache::generation(manifest);
    if request["accountGeneration"].as_str() != Some(generation.as_str()) {
        return Err("Connected calendars changed. Reopen this event before editing.".into());
    }
    let calendar_id = request["calendarId"]
        .as_str()
        .ok_or("Choose a writable Google calendar.")?;
    let calendar = manifest["calendars"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|value| value["id"].as_str() == Some(calendar_id))
        .ok_or("Choose a writable Google calendar.")?;
    if !matches!(calendar["accessRole"].as_str(), Some("owner" | "writer")) {
        return Err("Choose a writable Google calendar.".into());
    }
    Ok(calendar_id)
}

pub(super) fn change_existing<B: Backend>(
    backend: &mut B,
    calendar_id: &str,
    request: &Value,
    row: &Value,
    tz: Tz,
) -> Result<(), String> {
    if row["editable"] != true || row["etag"] != request["etag"] {
        return Err(
            "Sync and reopen this event before editing; some event types require Google Calendar."
                .into(),
        );
    }
    let uid = row["eventId"].as_str().ok_or("Invalid event identity")?;
    let source_rid = row["sourceRecurrenceId"].as_str().unwrap_or("");
    let current = backend.current(calendar_id, uid, source_rid)?;
    if google_events::fingerprint(&current) != row["etag"].as_str().unwrap_or("") {
        return Err("This event changed elsewhere. Sync and reopen it before editing.".into());
    }
    if request["action"] == "delete" {
        if request["confirmDelete"] != true {
            return Err("Confirm deletion of the selected event first.".into());
        }
        backend.delete(calendar_id, uid, row["recurrenceId"].as_str().unwrap_or(""))?;
    } else {
        let generated = if row["recurring"] == true && source_rid.is_empty() {
            row["recurrenceId"].as_str()
        } else {
            None
        };
        let ical = google_edit::patch_event(&current, &request["fields"], tz, generated)?;
        backend.update(calendar_id, &ical, row["recurring"] == true)?;
    }
    Ok(())
}
