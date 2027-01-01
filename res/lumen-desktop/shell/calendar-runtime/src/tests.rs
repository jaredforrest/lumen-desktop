use super::*;
use std::io::Write;
fn fixture(contents: &str) -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("icloud/personal");
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("one.ics");
    let mut file = fs::File::create(&path).unwrap();
    file.write_all(contents.as_bytes()).unwrap();
    (root, path)
}
fn dates() -> (NaiveDate, NaiveDate, Tz) {
    (
        parse_day("2026-10-08").unwrap(),
        parse_day("2026-10-01").unwrap(),
        chrono_tz::Europe::London,
    )
}
#[test]
fn parses_london_time_and_selected_date() {
    let (root, _) = fixture(
        "BEGIN:VCALENDAR\n\
         VERSION:2.0\n\
         BEGIN:VEVENT\n\
         UID:fixture\n\
         DTSTART:20261008T080000Z\n\
         DTEND:20261008T090000Z\n\
         SUMMARY:Appointment\n\
         END:VEVENT\n\
         END:VCALENDAR\n",
    );
    let (selected, month, tz) = dates();
    let result = read_icloud(root.path(), selected, month, tz);
    assert_eq!(result["events"][0]["startTime"], "09:00");
    assert_eq!(result["days"][0], "2026-10-08");
}
#[test]
fn excludes_weekly_exception_and_rejects_symlink() {
    let (root, path) = fixture(
        "BEGIN:VCALENDAR\n\
         VERSION:2.0\n\
         BEGIN:VEVENT\n\
         UID:fixture\n\
         DTSTART:20261001T080000Z\n\
         DTEND:20261001T090000Z\n\
         RRULE:FREQ=WEEKLY;COUNT=4\n\
         EXDATE:20261015T080000Z\n\
         SUMMARY:Recurring\n\
         END:VEVENT\n\
         END:VCALENDAR\n",
    );
    let (selected, month, tz) = dates();
    let result = read_icloud(root.path(), selected, month, tz);
    assert!(
        result["days"]
            .as_array()
            .unwrap()
            .iter()
            .any(|day| day == "2026-10-08")
    );
    assert!(
        !result["days"]
            .as_array()
            .unwrap()
            .iter()
            .any(|day| day == "2026-10-15")
    );
    let link = path.with_file_name("linked.ics");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let result = read_icloud(root.path(), selected, month, tz);
    assert!(result["warning"].as_str().unwrap().contains("linked"));
}
#[test]
fn detached_instance_replaces_master_and_cancelled_instance_disappears() {
    let (root, _) = fixture(
        "BEGIN:VCALENDAR\n\
         VERSION:2.0\n\
         BEGIN:VEVENT\n\
         UID:fixture\n\
         DTSTART;TZID=Europe/London:20261001T090000\n\
         DTEND;TZID=Europe/London:20261001T100000\n\
         RRULE:FREQ=WEEKLY;COUNT=3\n\
         SUMMARY:Original\n\
         END:VEVENT\n\
         BEGIN:VEVENT\n\
         UID:fixture\n\
         RECURRENCE-ID;TZID=Europe/London:20261008T090000\n\
         DTSTART;TZID=Europe/London:20261008T120000\n\
         DTEND;TZID=Europe/London:20261008T130000\n\
         SUMMARY:Moved\n\
         END:VEVENT\n\
         BEGIN:VEVENT\n\
         UID:fixture\n\
         RECURRENCE-ID;TZID=Europe/London:20261015T090000\n\
         DTSTART;TZID=Europe/London:20261015T090000\n\
         STATUS:CANCELLED\n\
         END:VEVENT\n\
         END:VCALENDAR\n",
    );
    let (selected, month, tz) = dates();
    let result = read_icloud(root.path(), selected, month, tz);
    let events = result["events"].as_array().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["title"], "Moved");
    assert_eq!(events[0]["startTime"], "12:00");
    assert_eq!(result["days"], json!(["2026-10-01", "2026-10-08"]));
}
#[test]
fn all_day_end_is_exclusive() {
    let (root, _) = fixture(
        "BEGIN:VCALENDAR\n\
         VERSION:2.0\n\
         BEGIN:VEVENT\n\
         UID:fixture\n\
         DTSTART;VALUE=DATE:20261008\n\
         DTEND;VALUE=DATE:20261010\n\
         SUMMARY:Two days\n\
         END:VEVENT\n\
         END:VCALENDAR\n",
    );
    let (selected, month, tz) = dates();
    let result = read_icloud(root.path(), selected, month, tz);
    assert_eq!(result["events"][0]["allDay"], true);
    assert_eq!(result["days"], json!(["2026-10-08", "2026-10-09"]));
}
#[test]
fn london_recurrence_keeps_wall_time_when_clocks_change() {
    let (root, _) = fixture(
        "BEGIN:VCALENDAR\n\
         VERSION:2.0\n\
         BEGIN:VEVENT\n\
         UID:fixture\n\
         DTSTART;TZID=Europe/London:20261024T090000\n\
         DTEND;TZID=Europe/London:20261024T100000\n\
         RRULE:FREQ=DAILY;COUNT=3\n\
         SUMMARY:Daily\n\
         END:VEVENT\n\
         END:VCALENDAR\n",
    );
    let month = parse_day("2026-10-01").unwrap();
    let tz = chrono_tz::Europe::London;
    let before = read_icloud(root.path(), parse_day("2026-10-24").unwrap(), month, tz);
    let after = read_icloud(root.path(), parse_day("2026-10-25").unwrap(), month, tz);
    assert_eq!(before["events"][0]["startTime"], "09:00");
    assert_eq!(after["events"][0]["startTime"], "09:00");
    assert_eq!(
        after["events"][0]["start"].as_f64().unwrap()
            - before["events"][0]["start"].as_f64().unwrap(),
        25.0 * 3600.0
    );
}

#[test]
fn month_range_checks_rollover_and_unrepresentable_dates() {
    let december = parse_day("2026-12-01").unwrap();
    let range = MonthRange::new(december, chrono_tz::UTC).unwrap();
    assert_eq!(range.hi.date_naive(), parse_day("2027-01-01").unwrap());
    assert!(MonthRange::new(NaiveDate::MAX, chrono_tz::UTC).is_none());
    let root = tempfile::tempdir().unwrap();
    let view = read_icloud(root.path(), december, NaiveDate::MAX, chrono_tz::UTC);
    assert_eq!(view["warning"], "Invalid calendar month");
}
