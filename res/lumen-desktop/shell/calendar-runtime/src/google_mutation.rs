//! Fail-closed Google calendar edits with exact generation and source revision.
use chrono::{Datelike, NaiveDate};
use chrono_tz::Tz;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

use crate::{eds, google_cache, google_edit, google_events, parse_day};

pub trait Backend {
    fn discover(&mut self) -> Result<Value, String>;
    fn current(&mut self, calendar: &str, uid: &str, rid: &str) -> Result<String, String>;
    fn create(&mut self, calendar: &str, ical: &str) -> Result<(), String>;
    fn update(&mut self, calendar: &str, ical: &str, recurring: bool) -> Result<(), String>;
    fn delete(&mut self, calendar: &str, uid: &str, rid: &str) -> Result<(), String>;
    fn sync(&mut self, root: &Path, month: NaiveDate) -> Result<(), String>;
}

#[derive(Default)]
pub struct NativeBackend {
    client: Option<(String, eds::WriteClient)>,
}
impl NativeBackend {
    fn client(&mut self, uid: &str) -> Result<&eds::WriteClient, String> {
        if self.client.as_ref().is_none_or(|(old, _)| old != uid) {
            self.client = Some((uid.to_owned(), eds::WriteClient::connect(uid)?));
        }
        self.client
            .as_ref()
            .map(|(_, client)| client)
            .ok_or_else(|| "Missing calendar client".into())
    }
}
impl Backend for NativeBackend {
    fn discover(&mut self) -> Result<Value, String> {
        eds::discover()
    }
    fn current(&mut self, calendar: &str, uid: &str, rid: &str) -> Result<String, String> {
        self.client(calendar)?.current(uid, rid)
    }
    fn create(&mut self, calendar: &str, ical: &str) -> Result<(), String> {
        self.client(calendar)?.create(ical).map(|_| ())
    }
    fn update(&mut self, calendar: &str, ical: &str, recurring: bool) -> Result<(), String> {
        self.client(calendar)?.update(ical, recurring)
    }
    fn delete(&mut self, calendar: &str, uid: &str, rid: &str) -> Result<(), String> {
        self.client(calendar)?.delete(uid, rid)
    }
    fn sync(&mut self, root: &Path, month: NaiveDate) -> Result<(), String> {
        google_cache::sync_month(root, month, false)
    }
}

fn displayed_row(
    root: &Path,
    request: &Value,
    month: NaiveDate,
    selected: NaiveDate,
    tz: Tz,
) -> Result<Value, String> {
    let (rows, _) = google_events::read_cached(root, month, tz)?;
    let selected = selected.to_string();
    rows.into_iter()
        .find(|row| {
            row["date"]
                .as_str()
                .is_some_and(|start| start <= selected.as_str())
                && row["endDate"]
                    .as_str()
                    .is_some_and(|end| end >= selected.as_str())
                && row["calendarId"] == request["calendarId"]
                && row["eventId"] == request["eventId"]
                && row["recurrenceId"].as_str() == request["recurrenceId"].as_str().or(Some(""))
        })
        .ok_or_else(|| {
            "Sync and reopen this event before editing; some event types require Google Calendar."
                .into()
        })
}

fn invalidate_other_months(root: &Path, month: NaiveDate) -> Result<(), String> {
    let displayed = google_cache::month_file(root, month);
    let Some(parent) = displayed.parent() else {
        return Ok(());
    };
    let Ok(entries) = fs::read_dir(parent) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path != displayed && path.extension().is_some_and(|value| value == "json") {
            fs::remove_file(path).map_err(|_| "The calendar cache could not be updated")?;
        }
    }
    Ok(())
}

mod write;
fn selection(request: &Value) -> Result<(NaiveDate, NaiveDate), String> {
    let month = parse_day(request["month"].as_str().unwrap_or(""))?;
    let selected = parse_day(request["selectedDate"].as_str().unwrap_or(""))?;
    if month.day() != 1 || month.year() != selected.year() || month.month() != selected.month() {
        return Err("Selected date must be in the displayed month".into());
    }
    Ok((month, selected))
}

pub fn mutate_with<B: Backend>(
    root: &Path,
    request: &Value,
    uid_suffix: &str,
    tz: Tz,
    backend: &mut B,
) -> Result<Value, String> {
    let settings = root.join("google-settings");
    let discovered = backend.discover()?;
    let manifest = google_cache::refresh_manifest(&settings, discovered)?;
    let calendar_id = write::writable_calendar(&manifest, request)?;
    let (month, selected) = selection(request)?;
    match request["action"].as_str().unwrap_or("") {
        "create" => {
            let ical = google_edit::create_event(
                request["operationId"].as_str().unwrap_or(""),
                uid_suffix,
                &request["fields"],
                tz,
            )?;
            backend.create(calendar_id, &ical)?;
        }
        "update" | "delete" => {
            let row = displayed_row(root, request, month, selected, tz)?;
            write::change_existing(backend, calendar_id, request, &row, tz)?;
        }
        _ => return Err("Unknown calendar action.".into()),
    }
    let warning = if invalidate_other_months(root, month)
        .and_then(|_| backend.sync(root, month))
        .is_err()
    {
        "The calendar service saved the change. Google sync may still be pending; try Sync Now."
    } else {
        ""
    };
    Ok(json!({"mutationSuccess":true,"mutationWarning":warning}))
}

pub fn mutate(root: &Path, request: &Value, uid_suffix: &str, tz: Tz) -> Result<Value, String> {
    mutate_with(root, request, uid_suffix, tz, &mut NativeBackend::default())
}

#[cfg(test)]
mod tests;
