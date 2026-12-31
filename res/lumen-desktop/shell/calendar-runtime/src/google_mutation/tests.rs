use super::*;
use std::fs;
const RAW: &str = "BEGIN:VEVENT\nUID:fixture\nDTSTART:20261008T080000Z\nDTEND:20261008T090000Z\nSUMMARY:Appointment\nX-EVOLUTION-CALDAV-ETAG:version-one\nEND:VEVENT\n";
fn manifest() -> Value {
    json!({"accounts":[{"id":"account"}],"calendars":[{"id":"source","accountId":"account","name":"Fixture",
                "accessRole":"writer"}],"pendingDiscovery":false})
}
struct Fake {
    raw: String,
    created: Vec<String>,
    updated: Vec<String>,
    update_recurring: Vec<bool>,
    deleted: Vec<String>,
    sync_fail: bool,
}
impl Fake {
    fn new() -> Self {
        Self {
            raw: RAW.into(),
            created: Vec::new(),
            updated: Vec::new(),
            update_recurring: Vec::new(),
            deleted: Vec::new(),
            sync_fail: false,
        }
    }
}
impl Backend for Fake {
    fn discover(&mut self) -> Result<Value, String> {
        Ok(manifest())
    }
    fn current(&mut self, _: &str, _: &str, _: &str) -> Result<String, String> {
        Ok(self.raw.clone())
    }
    fn create(&mut self, _: &str, ical: &str) -> Result<(), String> {
        self.created.push(ical.into());
        Ok(())
    }
    fn update(&mut self, _: &str, ical: &str, recurring: bool) -> Result<(), String> {
        self.updated.push(ical.into());
        self.update_recurring.push(recurring);
        Ok(())
    }
    fn delete(&mut self, _: &str, uid: &str, rid: &str) -> Result<(), String> {
        self.deleted.push(format!("{uid}:{rid}"));
        Ok(())
    }
    fn sync(&mut self, _: &Path, _: NaiveDate) -> Result<(), String> {
        if self.sync_fail {
            Err("offline".into())
        } else {
            Ok(())
        }
    }
}
fn fixture_with(raw: &str) -> (tempfile::TempDir, Value) {
    let root = tempfile::tempdir().unwrap();
    let settings = root.path().join("google-settings");
    fs::create_dir_all(&settings).unwrap();
    fs::write(
        settings.join("sources.json"),
        serde_json::to_vec(&manifest()).unwrap(),
    )
    .unwrap();
    let month = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
    let path = google_cache::month_file(root.path(), month);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path,
        serde_json::to_vec(&json!({"calendars":{"source":{"id":"source","name":"Fixture","accessRole":"writer",
                "events":[{"raw":raw,"ical":""}]}}})).unwrap()).unwrap();
    let (rows, _) =
        google_events::read_cached(root.path(), month, chrono_tz::Europe::London).unwrap();
    let mut request = rows
        .iter()
        .find(|row| row["date"] == "2026-10-08")
        .unwrap()
        .clone();
    request["month"] = json!(month.to_string());
    request["selectedDate"] = json!("2026-10-08");
    request["fields"] = json!({"title":"Updated","notes":"Note","location":"Room","allDay":false,
            "start":"2026-10-08T11:00","end":"2026-10-08T12:00"});
    request["operationId"] = json!("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    (root, request)
}
fn fixture() -> (tempfile::TempDir, Value) {
    fixture_with(RAW)
}
#[test]
fn update_preserves_revision_and_stale_remote_is_refused() {
    let (root, mut request) = fixture();
    let mut backend = Fake::new();
    request["action"] = json!("update");
    let saved = mutate_with(
        root.path(),
        &request,
        "@fixture.local",
        chrono_tz::Europe::London,
        &mut backend,
    )
    .unwrap();
    assert_eq!(saved["mutationSuccess"], true);
    assert_eq!(backend.updated.len(), 1);
    assert!(backend.updated[0].contains("X-EVOLUTION-CALDAV-ETAG:version-one"));
    let mut stale = Fake::new();
    stale.raw = RAW.replace("version-one", "version-two");
    assert!(
        mutate_with(
            root.path(),
            &request,
            "@fixture.local",
            chrono_tz::Europe::London,
            &mut stale
        )
        .unwrap_err()
        .contains("changed elsewhere")
    );
    assert!(stale.updated.is_empty());
}
#[test]
fn delete_needs_confirmation_and_create_has_stable_uid() {
    let (root, mut request) = fixture();
    let mut backend = Fake::new();
    request["action"] = json!("delete");
    assert!(
        mutate_with(
            root.path(),
            &request,
            "@fixture.local",
            chrono_tz::Europe::London,
            &mut backend
        )
        .unwrap_err()
        .contains("Confirm deletion")
    );
    request["confirmDelete"] = json!(true);
    mutate_with(
        root.path(),
        &request,
        "@fixture.local",
        chrono_tz::Europe::London,
        &mut backend,
    )
    .unwrap();
    assert_eq!(backend.deleted, vec!["fixture:"]);
    request["action"] = json!("create");
    mutate_with(
        root.path(),
        &request,
        "@fixture.local",
        chrono_tz::Europe::London,
        &mut backend,
    )
    .unwrap();
    assert!(backend.created[0].contains("UID:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa@fixture.local"));
}
#[test]
fn accepted_edit_stays_success_when_cache_refresh_fails() {
    let (root, mut request) = fixture();
    let mut backend = Fake::new();
    backend.sync_fail = true;
    request["action"] = json!("update");
    let result = mutate_with(
        root.path(),
        &request,
        "@fixture.local",
        chrono_tz::Europe::London,
        &mut backend,
    )
    .unwrap();
    assert_eq!(result["mutationSuccess"], true);
    assert!(
        result["mutationWarning"]
            .as_str()
            .unwrap()
            .contains("pending")
    );
}
#[test]
fn generated_occurrence_update_is_scoped_to_this_instance() {
    let raw = "BEGIN:VEVENT\nUID:fixture\nDTSTART:20261001T080000Z\nDTEND:20261001T090000Z\nRRULE:FREQ=WEEKLY;COUNT=3\nSUMMARY:Master\nX-EVOLUTION-CALDAV-ETAG:version-one\nEND:VEVENT\n";
    let (root, mut request) = fixture_with(raw);
    request["action"] = json!("update");
    let mut backend = Fake::new();
    backend.raw = raw.into();
    mutate_with(
        root.path(),
        &request,
        "@fixture.local",
        chrono_tz::Europe::London,
        &mut backend,
    )
    .unwrap();
    assert_eq!(backend.update_recurring, vec![true]);
    assert!(backend.updated[0].contains("RECURRENCE-ID:20261008T080000Z"));
    assert!(!backend.updated[0].contains("RRULE:"));
    assert!(backend.updated[0].contains("X-EVOLUTION-CALDAV-ETAG:version-one"));
}
