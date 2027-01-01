use super::*;
use serde_json::json;
fn fixture() -> Value {
    json!({"title":"Updated","notes":"Note","location":"Room","allDay":false,"start":"2026-10-08T11:00",
            "end":"2026-10-08T12:00"})
}
#[test]
fn preserves_revision_alarm_and_unknown_properties() {
    let raw = "BEGIN:VEVENT\n\
               UID:fixture\n\
               DTSTART:20261008T080000Z\n\
               DTEND:20261008T090000Z\n\
               SUMMARY:Old\n\
               X-EVOLUTION-CALDAV-ETAG:version-one\n\
               X-FIXTURE:keep\n\
               BEGIN:VALARM\n\
               ACTION:DISPLAY\n\
               TRIGGER:-PT15M\n\
               END:VALARM\n\
               END:VEVENT\n";
    let edited = patch_event(raw, &fixture(), chrono_tz::Europe::London, None).unwrap();
    assert!(edited.contains("X-FIXTURE:keep"));
    assert!(edited.contains("BEGIN:VALARM"));
    assert!(edited.contains("X-EVOLUTION-CALDAV-ETAG:version-one"));
    assert!(edited.contains("DTSTART:20261008T100000Z"));
    assert!(!edited.contains("SUMMARY:Old"));
}
#[test]
fn generated_instance_drops_master_rule_and_keeps_recurrence_id() {
    let raw = "BEGIN:VEVENT\n\
               UID:fixture\n\
               DTSTART;TZID=Europe/London:20261001T090000\n\
               DTEND;TZID=Europe/London:20261001T100000\n\
               RRULE:FREQ=WEEKLY;COUNT=4\n\
               END:VEVENT\n";
    let edited = patch_event(
        raw,
        &fixture(),
        chrono_tz::Europe::London,
        Some("20261008T090000"),
    )
    .unwrap();
    assert!(edited.contains("RECURRENCE-ID;TZID=Europe/London:20261008T090000"));
    assert!(!edited.contains("RRULE:"));
}
#[test]
fn rejects_invalid_fields_and_dst_overlap() {
    let raw = "BEGIN:VEVENT\nUID:fixture\nEND:VEVENT\n";
    let mut fields = fixture();
    fields["title"] = json!("");
    assert!(patch_event(raw, &fields, chrono_tz::Europe::London, None).is_err());
    let mut fields = fixture();
    fields["start"] = json!("2026-10-25T01:30");
    assert!(patch_event(raw, &fields, chrono_tz::Europe::London, None).is_err());
}
#[test]
fn all_day_end_is_saved_exclusive() {
    let mut fields = fixture();
    fields["allDay"] = json!(true);
    fields["start"] = json!("2026-10-08");
    fields["end"] = json!("2026-10-08");
    let raw = "BEGIN:VEVENT\nUID:fixture\nEND:VEVENT\n";
    let edited = patch_event(raw, &fields, chrono_tz::Europe::London, None).unwrap();
    assert!(edited.contains("DTEND;VALUE=DATE:20261009"));
}
