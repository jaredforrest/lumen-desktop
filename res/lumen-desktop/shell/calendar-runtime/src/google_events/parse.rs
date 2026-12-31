use super::snapshot::Originals;
use super::{
    BTreeMap, Calendar, Component, FromStr, HashSet, MAX_EVENTS, Tz, Value, display_component, eds,
    local,
};
pub(super) fn parse_source(source: &Value) -> Option<(Calendar, Originals)> {
    let mut originals = BTreeMap::new();
    let mut text = String::from("BEGIN:VCALENDAR\nVERSION:2.0\n");
    for entry in source["events"]
        .as_array()
        .into_iter()
        .flatten()
        .take(MAX_EVENTS + 1)
    {
        let Some(raw) = entry["raw"].as_str() else {
            continue;
        };
        let Some((uid, rid, _)) = eds::series_identity(raw) else {
            continue;
        };
        let Some(clean) = display_component(raw) else {
            continue;
        };
        if Calendar::from_str(&format!(
            "BEGIN:VCALENDAR\nVERSION:2.0\n{clean}END:VCALENDAR\n"
        ))
        .is_err()
        {
            continue;
        }
        originals.insert((uid, rid), raw.to_owned());
        text.push_str(&clean);
    }
    text.push_str("END:VCALENDAR\n");
    let calendar = Calendar::from_str(&text).ok()?;
    if calendar.calendar_events().any(|view| {
        view.event().property_value("RRULE").is_some_and(|rule| {
            rule.to_ascii_uppercase().contains("FREQ=SECONDLY")
                || rule.to_ascii_uppercase().contains("FREQ=MINUTELY")
        })
    }) {
        return None;
    }
    Some((calendar, originals))
}
pub(super) fn overrides(calendar: &Calendar, tz: Tz) -> HashSet<(String, i64)> {
    calendar
        .calendar_events()
        .filter_map(|view| {
            let event = view.event();
            Some((
                event.get_uid()?.to_owned(),
                local(event.get_recurrence_id()?, tz)?.timestamp(),
            ))
        })
        .collect()
}
