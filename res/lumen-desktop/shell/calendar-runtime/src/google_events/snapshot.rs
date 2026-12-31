use super::{
    BTreeMap, BTreeSet, Calendar, Component, DateTime, Duration, EventLike, HashSet, MAX_EVENTS,
    NaiveDate, NaiveTime, Tz, Value, bounded, editable, fingerprint, has_property, json, localize,
    next_month, recurrence_id,
};
use crate::occurrences;
pub(super) type Originals = BTreeMap<(String, String), String>;
struct Source<'a> {
    calendar_id: &'a str,
    source: &'a Value,
    generation: &'a str,
    originals: Originals,
    overrides: HashSet<(String, i64)>,
}
use super::parse::{overrides, parse_source};
struct Month {
    month: NaiveDate,
    tz: Tz,
    lo: DateTime<Tz>,
    hi: DateTime<Tz>,
    count: usize,
    rows: Vec<Value>,
    marks: BTreeSet<String>,
}
/// Render an already fetched bounded snapshot, useful before publishing it.
pub fn rows_from_snapshot(
    cache: &Value,
    generation: &str,
    month: NaiveDate,
    tz: Tz,
) -> Result<(Vec<Value>, BTreeSet<String>), String> {
    let lo = localize(tz, month.and_time(NaiveTime::MIN)).ok_or("Invalid calendar month")?;
    let hi =
        localize(tz, next_month(month).and_time(NaiveTime::MIN)).ok_or("Invalid calendar month")?;
    let mut output = Month {
        month,
        tz,
        lo,
        hi,
        count: 0,
        rows: Vec::new(),
        marks: BTreeSet::new(),
    };
    for (calendar_id, source) in cache["calendars"].as_object().into_iter().flatten() {
        let Some((calendar, originals)) = parse_source(source) else {
            continue;
        };
        let context = Source {
            calendar_id,
            source,
            generation,
            originals,
            overrides: overrides(&calendar, tz),
        };
        output.render(&calendar, &context)?;
    }
    Ok((output.rows, output.marks))
}
impl Month {
    fn render(&mut self, calendar: &Calendar, context: &Source) -> Result<(), String> {
        let Self {
            month, tz, lo, hi, ..
        } = *self;
        let originals = &context.originals;
        let overrides = &context.overrides;
        for view in calendar.calendar_events() {
            let event = view.event();
            if event
                .property_value("STATUS")
                .is_some_and(|value| value.eq_ignore_ascii_case("CANCELLED"))
            {
                continue;
            }
            let Some(uid) = event.get_uid() else { continue };
            let Some(start_value) = event.get_start() else {
                continue;
            };
            let Some(expansion) =
                occurrences::expand(&view, start_value.clone(), tz, lo, hi, MAX_EVENTS)
            else {
                continue;
            };
            self.count += expansion.starts.len();
            if self.count > MAX_EVENTS {
                return Err("Too many events in this month to display safely.".into());
            }
            let detached = event.get_recurrence_id().is_some();
            let master = originals.get(&(uid.to_owned(), String::new()));
            let master_recurring = master.is_some_and(|raw| {
                ["RRULE", "RDATE", "EXDATE", "EXRULE"]
                    .iter()
                    .any(|key| has_property(raw, key))
            });
            for &start in &expansion.starts {
                if !detached && overrides.contains(&(uid.to_owned(), start.timestamp())) {
                    continue;
                }
                let end = expansion.end(start);
                if start >= hi || end <= lo {
                    continue;
                }
                let rid = if detached {
                    event
                        .property_value("RECURRENCE-ID")
                        .unwrap_or("")
                        .to_owned()
                } else if master_recurring {
                    recurrence_id(start, &start_value, tz)
                } else {
                    String::new()
                };

                occurrences::mark(&mut self.marks, month, next_month(month), start, end);
                self.rows
                    .push(context.row(event, uid, rid, expansion.all_day, start, end));
            }
        }
        Ok(())
    }
}
impl Source<'_> {
    fn row(
        &self,
        event: &impl EventLike,
        uid: &str,
        rid: String,
        all_day: bool,
        start: DateTime<Tz>,
        end: DateTime<Tz>,
    ) -> Value {
        let Self {
            calendar_id,
            source,
            generation,
            ref originals,
            ..
        } = *self;
        let name = source["name"].as_str().unwrap_or("");
        let role = source["accessRole"].as_str().unwrap_or("unknown");
        let source_rid = if originals.contains_key(&(uid.to_owned(), rid.clone())) {
            rid.clone()
        } else {
            String::new()
        };
        let original = originals
            .get(&(uid.to_owned(), source_rid.clone()))
            .map(String::as_str)
            .unwrap_or("");
        let row = json!({
            "id":fingerprint(&format!("{generation}{calendar_id}{uid}{rid}")),
            "provider":"Google","calendar":name,"calendarId":calendar_id,
            "eventId":uid,"recurrenceId":rid,"sourceRecurrenceId":source_rid,
            "etag":if original.is_empty(){String::new()}else{fingerprint(original)},
            "accountGeneration":generation,"recurring":!rid.is_empty(),
            "editable":editable(role,event,original),
            "title":bounded(event.get_summary(),1000,"Untitled event"),
            "notes":bounded(event.property_value("DESCRIPTION"),8000,""),
            "location":bounded(event.property_value("LOCATION"),1000,""),
            "allDay":all_day,"date":start.date_naive().to_string(),
            "endDate":(end-Duration::microseconds(1)).date_naive().to_string(),
            "startTime":start.format("%H:%M").to_string(),
            "endTime":end.format("%H:%M").to_string(),"start":start.timestamp() as f64,
            "editStart":if all_day {start.date_naive().to_string()}else{start.format("%Y-%m-%dT%H:%M").to_string()},
            "editEnd":if all_day {(end-Duration::days(1)).date_naive().to_string()}
            else{end.format("%Y-%m-%dT%H:%M").to_string()}
        });
        #[cfg(feature = "color")]
        let row = {
            let mut row = row;
            row["color"] = json!(source["color"].as_str().unwrap_or(""));
            row
        };
        row
    }
}
