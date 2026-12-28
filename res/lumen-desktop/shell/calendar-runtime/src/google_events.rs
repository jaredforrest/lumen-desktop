//! Render bounded Google cache entries without accessing the network or tokens.
use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Timelike};
use chrono_tz::Tz;
use icalendar::{Calendar, CalendarDateTime, Component, DatePerhapsTime, EventLike};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;
use std::str::FromStr;

use crate::{bounded, local, localize, next_month};
use crate::{eds, google_cache};

const MAX_EVENTS: usize = 10_000;
const DISPLAY_PROPERTIES: &[&str] = &[
    "UID",
    "DTSTART",
    "DTEND",
    "DURATION",
    "RRULE",
    "RDATE",
    "EXDATE",
    "EXRULE",
    "RECURRENCE-ID",
    "STATUS",
    "SUMMARY",
    "DESCRIPTION",
    "LOCATION",
];

fn unfolded(raw: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if (line.starts_with(' ') || line.starts_with('\t')) && !lines.is_empty() {
            lines.last_mut().unwrap().push_str(&line[1..]);
        } else {
            lines.push(line.to_owned());
        }
    }
    lines
}

/// Keep the recurrence/display fields while excluding vendor properties and
/// nested alarms that the narrower recurrence parser cannot interpret.
fn display_component(raw: &str) -> Option<String> {
    let mut result = String::new();
    let mut in_event = false;
    let mut nested = 0usize;
    for line in unfolded(raw) {
        let upper = line.to_ascii_uppercase();
        if upper == "BEGIN:VEVENT" {
            in_event = true;
            result.push_str("BEGIN:VEVENT\n");
            continue;
        }
        if !in_event {
            continue;
        }
        if upper.starts_with("BEGIN:") {
            nested += 1;
            continue;
        }
        if upper.starts_with("END:") && upper != "END:VEVENT" {
            nested = nested.saturating_sub(1);
            continue;
        }
        if upper == "END:VEVENT" && nested == 0 {
            result.push_str("END:VEVENT\n");
            return Some(result);
        }
        if nested > 0 {
            continue;
        }
        let Some((head, _)) = line.split_once(':') else {
            continue;
        };
        let key = head.split(';').next()?.to_ascii_uppercase();
        if DISPLAY_PROPERTIES.contains(&key.as_str()) {
            result.push_str(&line);
            result.push('\n');
        }
    }
    None
}

fn has_property(raw: &str, name: &str) -> bool {
    unfolded(raw).iter().any(|line| {
        line.split_once(':').is_some_and(|(head, _)| {
            head.split(';')
                .next()
                .is_some_and(|key| key.eq_ignore_ascii_case(name))
        })
    })
}

fn recurrence_id(start: DateTime<Tz>, value: &DatePerhapsTime, tz: Tz) -> String {
    match value {
        DatePerhapsTime::Date(_) => start.format("%Y%m%d").to_string(),
        DatePerhapsTime::DateTime(CalendarDateTime::Utc(_)) => start
            .with_timezone(&chrono::Utc)
            .format("%Y%m%dT%H%M%SZ")
            .to_string(),
        DatePerhapsTime::DateTime(CalendarDateTime::Floating(_)) => {
            start.with_timezone(&tz).format("%Y%m%dT%H%M%S").to_string()
        }
        DatePerhapsTime::DateTime(CalendarDateTime::WithTimezone { tzid, .. }) => {
            let source = tzid.parse::<Tz>().unwrap_or(tz);
            start
                .with_timezone(&source)
                .format("%Y%m%dT%H%M%S")
                .to_string()
        }
    }
}

fn editable(role: &str, event: &impl EventLike, original: &str) -> bool {
    if !matches!(role, "writer" | "owner")
        || original.is_empty()
        || has_property(original, "ATTENDEE")
        || has_property(original, "X-GOOGLE-EVENT-TYPE")
    {
        return false;
    }
    if [("SUMMARY", 1000), ("DESCRIPTION", 8000), ("LOCATION", 1000)]
        .iter()
        .any(|(key, limit)| {
            event
                .property_value(key)
                .is_some_and(|value| value.chars().count() > *limit)
        })
    {
        return false;
    }
    for value in [event.get_start(), event.get_end()].into_iter().flatten() {
        let timed = !matches!(value, DatePerhapsTime::Date(_));
        if let Some(date) = local(value, chrono_tz::UTC) {
            if timed && (date.second() != 0 || date.nanosecond() != 0) {
                return false;
            }
        }
    }
    true
}

pub(crate) fn fingerprint(text: &str) -> String {
    hex::encode(Sha256::digest(text.replace("\r\n", "\n").as_bytes()))
}

/// Return month rows and marked dates from the saved generation only.
pub fn read_cached(
    root: &Path,
    month: NaiveDate,
    tz: Tz,
) -> Result<(Vec<Value>, BTreeSet<String>), String> {
    let cache = google_cache::read_month(root, month);
    let generation = google_cache::metadata_dir(&root.join("google-settings"))
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    rows_from_snapshot(&cache, &generation, month, tz)
}

mod parse;
mod snapshot;
pub use snapshot::rows_from_snapshot;
#[cfg(test)]
mod tests;
