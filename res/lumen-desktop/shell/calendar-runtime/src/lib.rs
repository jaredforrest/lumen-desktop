//! Bounded iCloud mirror reader for the Rust calendar migration.
//! EDS discovery and writes remain behind the existing service until the native adapter is ported.
#[cfg(feature = "eds")]
pub mod eds;
#[cfg(feature = "eds")]
pub mod google_cache;
#[cfg(feature = "eds")]
pub mod google_edit;
#[cfg(feature = "eds")]
pub mod google_events;
#[cfg(feature = "eds")]
pub mod google_mutation;
#[cfg(feature = "eds")]
pub mod service;
use chrono::{
    DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike,
};
use chrono_tz::Tz;
use icalendar::{Calendar, CalendarDateTime, Component, DatePerhapsTime, EventLike};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

const MAX_FILES: usize = 10_000;
const MAX_BYTES: u64 = 2 * 1024 * 1024;
const MAX_OCCURRENCES: usize = 10_000;

pub fn parse_day(value: &str) -> Result<NaiveDate, String> {
    if value.len() != 10
        || value.as_bytes().get(4) != Some(&b'-')
        || value.as_bytes().get(7) != Some(&b'-')
    {
        return Err("Use a date in YYYY-MM-DD format".into());
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| "Use a date in YYYY-MM-DD format".into())
}

pub(crate) fn localize(tz: Tz, date: NaiveDateTime) -> Option<DateTime<Tz>> {
    tz.from_local_datetime(&date).earliest()
}

pub(crate) fn local(value: DatePerhapsTime, tz: Tz) -> Option<DateTime<Tz>> {
    match value {
        DatePerhapsTime::Date(day) => localize(tz, day.and_hms_opt(0, 0, 0)?),
        DatePerhapsTime::DateTime(CalendarDateTime::Utc(value)) => Some(value.with_timezone(&tz)),
        DatePerhapsTime::DateTime(CalendarDateTime::Floating(value)) => localize(tz, value),
        DatePerhapsTime::DateTime(CalendarDateTime::WithTimezone { date_time, tzid }) => {
            let source_tz = tzid.parse::<Tz>().ok()?;
            Some(localize(source_tz, date_time)?.with_timezone(&tz))
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct MonthRange {
    lo: DateTime<Tz>,
    hi: DateTime<Tz>,
}

impl MonthRange {
    fn new(month: NaiveDate, tz: Tz) -> Option<Self> {
        let next = month
            .with_day(1)?
            .checked_add_months(chrono::Months::new(1))?;
        Some(Self {
            lo: localize(tz, month.and_time(NaiveTime::MIN))?,
            hi: localize(tz, next.and_time(NaiveTime::MIN))?,
        })
    }
}

#[cfg(feature = "eds")]
fn unfolded(raw: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix([' ', '\t'])
            && let Some(previous) = lines.last_mut()
        {
            previous.push_str(rest);
        } else {
            lines.push(line.to_owned());
        }
    }
    lines
}

pub(crate) fn bounded(value: Option<&str>, limit: usize, fallback: &str) -> String {
    value.unwrap_or(fallback).chars().take(limit).collect()
}

pub(crate) fn end_for(
    event: &impl EventLike,
    start: DateTime<Tz>,
    all_day: bool,
    tz: Tz,
) -> DateTime<Tz> {
    let end = event
        .get_end()
        .and_then(|value| local(value, tz))
        .or_else(|| {
            let raw = event.property_value("DURATION")?;
            let parsed = iso8601::duration(raw).ok()?;
            let elapsed = Duration::from_std(parsed.into()).ok()?;
            start.checked_add_signed(elapsed)
        })
        .or_else(|| {
            start.checked_add_signed(if all_day {
                Duration::days(1)
            } else {
                Duration::seconds(1)
            })
        });
    match end {
        Some(end) if end > start => end,
        _ => start + Duration::seconds(1),
    }
}

fn push_warning(warnings: &mut Vec<String>, message: &str) {
    if !warnings.iter().any(|old| old == message) {
        warnings.push(message.into());
    }
}

mod icloud_events;
mod mirror;
mod occurrences;
pub use mirror::read_icloud;
#[cfg(test)]
mod tests;
