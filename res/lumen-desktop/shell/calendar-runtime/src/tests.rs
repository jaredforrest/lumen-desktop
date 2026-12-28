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
        "BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:fixture\nDTSTART:20261008T080000Z\nDTEND:20261008T090000Z\nSUMMARY:Appointment\nEND:VEVENT\nEND:VCALENDAR\n",
    );
    let (selected, month, tz) = dates();
    let result = read_icloud(root.path(), selected, month, tz);
    assert_eq!(result["events"][0]["startTime"], "09:00");
    assert_eq!(result["days"][0], "2026-10-08");
}
#[test]
fn excludes_weekly_exception_and_rejects_symlink() {
    let (root, path) = fixture(
        "BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:fixture\nDTSTART:20261001T080000Z\nDTEND:20261001T090000Z\nRRULE:FREQ=WEEKLY;COUNT=4\nEXDATE:20261015T080000Z\nSUMMARY:Recurring\nEND:VEVENT\nEND:VCALENDAR\n",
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
        "BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:fixture\nDTSTART;TZID=Europe/London:20261001T090000\nDTEND;TZID=Europe/London:20261001T100000\nRRULE:FREQ=WEEKLY;COUNT=3\nSUMMARY:Original\nEND:VEVENT\nBEGIN:VEVENT\nUID:fixture\nRECURRENCE-ID;TZID=Europe/London:20261008T090000\nDTSTART;TZID=Europe/London:20261008T120000\nDTEND;TZID=Europe/London:20261008T130000\nSUMMARY:Moved\nEND:VEVENT\nBEGIN:VEVENT\nUID:fixture\nRECURRENCE-ID;TZID=Europe/London:20261015T090000\nDTSTART;TZID=Europe/London:20261015T090000\nSTATUS:CANCELLED\nEND:VEVENT\nEND:VCALENDAR\n",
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
        "BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:fixture\nDTSTART;VALUE=DATE:20261008\nDTEND;VALUE=DATE:20261010\nSUMMARY:Two days\nEND:VEVENT\nEND:VCALENDAR\n",
    );
    let (selected, month, tz) = dates();
    let result = read_icloud(root.path(), selected, month, tz);
    assert_eq!(result["events"][0]["allDay"], true);
    assert_eq!(result["days"], json!(["2026-10-08", "2026-10-09"]));
}
#[test]
fn london_recurrence_keeps_wall_time_when_clocks_change() {
    let (root, _) = fixture(
        "BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:fixture\nDTSTART;TZID=Europe/London:20261024T090000\nDTEND;TZID=Europe/London:20261024T100000\nRRULE:FREQ=DAILY;COUNT=3\nSUMMARY:Daily\nEND:VEVENT\nEND:VCALENDAR\n",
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
