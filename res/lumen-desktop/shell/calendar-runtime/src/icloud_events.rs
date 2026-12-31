use super::{
    BTreeSet, Calendar, Component, DateTime, Digest, Duration, EventLike, HashSet, MAX_OCCURRENCES,
    Path, Sha256, Timelike, Tz, Value, bounded, json, local, occurrences, push_warning,
};
#[cfg(feature = "color")]
fn calendar_color(calendar: &Calendar) -> String {
    let raw = calendar
        .property_value("COLOR")
        .or_else(|| calendar.property_value("X-LUMEN-CALENDAR-COLOR"))
        .unwrap_or("");
    if (raw.len() == 7 || raw.len() == 9)
        && raw.starts_with('#')
        && raw[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return raw[..7].to_owned();
    }
    String::new()
}

fn eligible(event: &impl EventLike, warnings: &mut Vec<String>) -> bool {
    if event
        .property_value("STATUS")
        .is_some_and(|value| value.eq_ignore_ascii_case("CANCELLED"))
    {
        return false;
    }
    if event.property_value("RRULE").is_some_and(|rule| {
        rule.to_ascii_uppercase().contains("FREQ=SECONDLY")
            || rule.to_ascii_uppercase().contains("FREQ=MINUTELY")
    }) {
        push_warning(
            warnings,
            "Sub-hourly recurring events are not shown in this calendar view",
        );
        return false;
    }
    true
}
fn make_row(
    event: &impl EventLike,
    source: &EventFile,
    all_day: bool,
    start: DateTime<Tz>,
    end: DateTime<Tz>,
) -> Value {
    let identity = format!(
        "iCloud:{}{}{}",
        source
            .path
            .strip_prefix(source.mirror)
            .unwrap_or(source.path)
            .display(),
        event.property_value("UID").unwrap_or(""),
        start.to_rfc3339()
    );
    let id = hex::encode(Sha256::digest(identity.as_bytes()));
    json!({
        "id":id,"title":bounded(event.get_summary(),1000,"Untitled event"),
        "notes":bounded(event.property_value("DESCRIPTION"),8000,""),
        "location":bounded(event.property_value("LOCATION"),1000,""),
        "calendar":source.name,"provider":"iCloud","allDay":all_day,
        "date":start.date_naive().to_string(),
        "endDate":(end-Duration::microseconds(1)).date_naive().to_string(),
        "startTime":format!("{:02}:{:02}",start.hour(),start.minute()),
        "endTime":format!("{:02}:{:02}",end.hour(),end.minute()),
        "start":start.timestamp() as f64,
    })
}
pub(super) struct EventFile<'a> {
    pub path: &'a Path,
    pub mirror: &'a Path,
    pub name: &'a str,
}

#[derive(Default)]
pub(super) struct Events {
    pub rows: Vec<Value>,
    pub marks: BTreeSet<String>,
    pub warnings: Vec<String>,
    pub occurrences: usize,
}

pub(super) fn event_rows(
    calendar: &Calendar,
    source: EventFile,
    range: super::MonthRange,
    events: &mut Events,
) {
    let Events {
        rows,
        marks,
        warnings,
        occurrences,
    } = events;
    let super::MonthRange { lo, hi } = range;
    let tz = lo.timezone();
    #[cfg(feature = "color")]
    let color = calendar_color(calendar);
    let overrides = overrides(calendar, tz);
    for view in calendar.calendar_events() {
        let event = view.event();

        if !eligible(event, warnings) {
            continue;
        }
        let Some(expansion) = event
            .get_start()
            .and_then(|start| occurrences::expand(&view, start, range, MAX_OCCURRENCES))
        else {
            push_warning(warnings, "An unreadable calendar event was skipped");
            continue;
        };
        let detached = event.get_recurrence_id().is_some();
        *occurrences += expansion.starts.len();
        if *occurrences > MAX_OCCURRENCES {
            push_warning(
                warnings,
                "Too many events in this month; some events were omitted",
            );
            return;
        }
        for &start in &expansion.starts {
            if !detached
                && overrides.contains(&(
                    event.property_value("UID").unwrap_or("").to_owned(),
                    start.timestamp(),
                ))
            {
                continue;
            }
            let end = expansion.end(start);
            if start >= hi || end <= lo {
                continue;
            }
            occurrences::mark(marks, lo.date_naive(), hi.date_naive(), start, end);
            let row = make_row(event, &source, expansion.all_day, start, end);
            #[cfg(feature = "color")]
            let row = with_color(row, &color);
            rows.push(row);
        }
    }
}
fn overrides(calendar: &Calendar, tz: Tz) -> HashSet<(String, i64)> {
    // A detached VEVENT replaces the matching instance of its master. Include
    // cancelled instances here so the original occurrence also disappears.
    calendar
        .calendar_events()
        .filter_map(|view| {
            let event = view.event();
            let uid = event.property_value("UID")?;
            let rid = local(event.get_recurrence_id()?, tz)?;
            Some((uid.to_owned(), rid.timestamp()))
        })
        .collect()
}
#[cfg(feature = "color")]
fn with_color(mut row: Value, color: &str) -> Value {
    row["color"] = json!(color);
    row
}
