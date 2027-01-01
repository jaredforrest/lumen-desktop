use super::*;
#[test]
fn patched_event_is_accepted_by_native_ical_parser() {
    let original = "BEGIN:VEVENT\n\
                    UID:fixture\n\
                    DTSTART:20261008T080000Z\n\
                    DTEND:20261008T090000Z\n\
                    X-EVOLUTION-CALDAV-ETAG:version-one\n\
                    BEGIN:VALARM\n\
                    ACTION:DISPLAY\n\
                    TRIGGER:-PT15M\n\
                    END:VALARM\n\
                    END:VEVENT\n";
    let fields = json!({"title":"Updated","notes":"Note","location":"Room","allDay":false,"start":"2026-10-08T11:00",
            "end":"2026-10-08T12:00"});
    let edited =
        crate::google_edit::patch_event(original, &fields, chrono_tz::Europe::London, None)
            .unwrap();
    let input = CString::new(edited).unwrap();
    // SAFETY: The parser returns a full GObject reference on success.
    let component = Object(unsafe { i_cal_component_new_from_string(input.as_ptr()) });
    assert!(!component.0.is_null());
}
#[cfg(feature = "color")]
#[test]
fn calendar_colors_are_bounded_to_rgb_hex() {
    assert_eq!(discovery::bounded_color("#aabbccdd"), "#aabbcc");
    assert_eq!(discovery::bounded_color("red"), "");
}
#[test]
fn recurrence_identity_is_extracted_from_native_event_text() {
    let raw = "BEGIN:VEVENT\n\
               UID:fixture\n\
               RECURRENCE-ID;TZID=Europe/London:20261008T090000\n\
               DTSTART;TZID=Europe/London:20261008T120000\n\
               END:VEVENT\n";
    assert_eq!(
        series_identity(raw),
        Some(("fixture".into(), "20261008T090000".into(), true))
    );
    assert_eq!(series_identity("not an event"), None);
}
#[test]
fn selects_exact_event_from_native_master_calendar() {
    let raw = "BEGIN:VCALENDAR\r\n\
               VERSION:2.0\r\n\
               BEGIN:VEVENT\r\n\
               UID:fixture\r\n\
               DTSTART:20261008T080000Z\r\n\
               END:VEVENT\r\n\
               BEGIN:VEVENT\r\n\
               UID:fixture\r\n\
               RECURRENCE-ID:20261009T080000Z\r\n\
               DTSTART:20261009T090000Z\r\n\
               END:VEVENT\r\n\
               END:VCALENDAR\r\n";
    let master = select_event_text(raw, "fixture", "").unwrap();
    assert!(master.contains("DTSTART:20261008T080000Z"));
    assert!(!master.contains("RECURRENCE-ID"));
    let detached = select_event_text(raw, "fixture", "20261009T080000Z").unwrap();
    assert!(detached.contains("DTSTART:20261009T090000Z"));
    assert!(select_event_text(raw, "fixture", "20261010T080000Z").is_err());
}
#[test]
fn access_roles_follow_exact_account_and_source_pair() {
    let old = json!({"calendars":[{"accountId":"one","id":"shared","accessRole":"writer"}]});
    let mut changed = json!({"calendars":[
        {"accountId":"one","id":"shared","accessRole":"unknown"},
        {"accountId":"two","id":"shared","accessRole":"unknown"}]});
    preserve_access_roles(&old, &mut changed);
    assert_eq!(changed["calendars"][0]["accessRole"], "writer");
    assert_eq!(changed["calendars"][1]["accessRole"], "unknown");
}
