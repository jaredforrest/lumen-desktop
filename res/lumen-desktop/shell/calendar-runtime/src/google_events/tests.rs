use super::*;
use std::fs;
fn fixture(events: Vec<&str>) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let settings = root.path().join("google-settings");
    fs::create_dir_all(&settings).unwrap();
    fs::write(settings.join("sources.json"),
        serde_json::to_vec(&json!({"accounts":[{"id":"account"}],"calendars":[{"id":"source","accountId":"account"}]}))
            .unwrap()).unwrap();
    let month = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
    let path = google_cache::month_file(root.path(), month);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let events:Vec<Value>=events.into_iter().map(|raw|json!({"raw":raw,
                "ical":format!("BEGIN:VCALENDAR\nVERSION:2.0\n{raw}END:VCALENDAR\n")})).collect();
    fs::write(path,
        serde_json::to_vec(&json!({"calendars":{"source":{"id":"source","name":"Fixture","accessRole":"writer",
                "color":"#ac44cf","events":events}}})).unwrap()).unwrap();
    root
}
#[test]
fn oneoff_and_vendor_fields_keep_editable_london_row() {
    let root = fixture(vec![
        "BEGIN:VEVENT\n\
         UID:fixture\n\
         DTSTART:20261008T080000Z\n\
         DTEND:20261008T090000Z\n\
         SUMMARY:Appointment\n\
         X-EVOLUTION-CALDAV-ETAG:version-one\n\
         END:VEVENT\n",
    ]);
    let (rows, days) = read_cached(
        root.path(),
        NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
        chrono_tz::Europe::London,
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["startTime"], "09:00");
    assert_eq!(rows[0]["recurrenceId"], "");
    assert_eq!(rows[0]["editable"], true);
    if cfg!(feature = "color") {
        assert_eq!(rows[0]["color"], "#ac44cf");
    } else {
        assert!(rows[0].get("color").is_none());
    }
    assert!(days.contains("2026-10-08"));
}
#[test]
fn weekly_exception_and_detached_override() {
    let master = "BEGIN:VEVENT\n\
                  UID:fixture\n\
                  DTSTART:20261001T080000Z\n\
                  DTEND:20261001T090000Z\n\
                  RRULE:FREQ=WEEKLY;COUNT=4\n\
                  EXDATE:20261015T080000Z\n\
                  SUMMARY:Master\n\
                  END:VEVENT\n";
    let moved = "BEGIN:VEVENT\n\
                 UID:fixture\n\
                 RECURRENCE-ID:20261008T080000Z\n\
                 DTSTART:20261008T110000Z\n\
                 DTEND:20261008T120000Z\n\
                 SUMMARY:Moved\n\
                 END:VEVENT\n";
    let root = fixture(vec![master, moved]);
    let (rows, days) = read_cached(
        root.path(),
        NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
        chrono_tz::Europe::London,
    )
    .unwrap();
    assert_eq!(rows.len(), 3);
    assert!(!days.contains("2026-10-15"));
    assert_eq!(
        rows.iter()
            .filter(|row| row["date"] == "2026-10-08")
            .count(),
        1
    );
    assert_eq!(
        rows.iter().find(|row| row["date"] == "2026-10-08").unwrap()["title"],
        "Moved"
    );
}
#[test]
fn all_day_end_is_exclusive_and_attendee_events_are_protected() {
    let day =
        "BEGIN:VEVENT\nUID:day\nDTSTART;VALUE=DATE:20261008\nDTEND;VALUE=DATE:20261010\nSUMMARY:Two days\nEND:VEVENT\n";
    let attendee = "BEGIN:VEVENT\n\
                    UID:guest\n\
                    DTSTART:20261008T080000Z\n\
                    DTEND:20261008T090000Z\n\
                    ATTENDEE:mailto:fixture@example.org\n\
                    SUMMARY:Invitation\n\
                    END:VEVENT\n";
    let root = fixture(vec![day, attendee]);
    let (rows, days) = read_cached(
        root.path(),
        NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
        chrono_tz::Europe::London,
    )
    .unwrap();
    let all_day = rows.iter().find(|row| row["eventId"] == "day").unwrap();
    assert_eq!(all_day["allDay"], true);
    assert_eq!(all_day["editEnd"], "2026-10-09");
    assert!(days.contains("2026-10-09"));
    assert!(!days.contains("2026-10-10"));
    assert_eq!(
        rows.iter().find(|row| row["eventId"] == "guest").unwrap()["editable"],
        false
    );
}
