use super::sync::{retry_once, sync_month_with};
use super::*;
#[test]
fn cached_diagnostics_never_forward_arbitrary_values() {
    let saved = json!({"categories":["temporary","private fixture",42,"temporary"]});
    assert_eq!(categories(&saved), vec!["temporary"]);
    assert!(categories(&json!({})).is_empty());
}
#[test]
fn fingerprint_matches_existing_cache_generation() {
    let value = json!({"accounts":[{"id":"account"}],"calendars":[{"accountId":"account","id":"calendar"}]});
    assert_eq!(
        generation(&value),
        "0ca1d9f62d295250b019c1d6474dba31f28c695ad38f4e1266b19872bbcf96fa"
    );
}
#[test]
fn failed_sync_keeps_previous_download_and_success_time() {
    let root = tempfile::tempdir().unwrap();
    let month = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
    let discovery = || {
        Ok(
            json!({"accounts":[{"id":"account"}],"calendars":[{"id":"calendar","accountId":"account","name":"Fixture",
                        "accessRole":"unknown"}],"pendingDiscovery":false}),
        )
    };
    sync_month_with(root.path(),month,discovery,
        |_|Ok(json!({"events":[{"raw":"fixture","ical":"fixture"}],"accessRole":"writer","online":true}))).unwrap();
    let saved = read_json(&month_file(root.path(), month), json!({}));
    let bytes = fs::read(month_file(root.path(), month)).unwrap();
    let success = cached_status(&root.path().join("google-settings"))["lastSuccess"].clone();
    assert!(!success.as_str().unwrap().is_empty());
    let mut attempts = 0;
    let failed = sync_month_with(
        root.path(),
        month,
        discovery,
        retry_once(true, Instant::now(), |_, deadline| {
            attempts += 1;
            assert_eq!(deadline.is_some(), attempts == 2);
            Err(FetchError::Temporary)
        }),
    );
    assert_eq!(attempts, 2);
    assert_eq!(
        cached_status(&root.path().join("google-settings"))["categories"],
        json!(["temporary"])
    );
    assert!(
        cached_status(&root.path().join("google-settings"))["error"]
            .as_str()
            .unwrap()
            .contains("temporarily")
    );
    assert!(failed.is_err());
    let retained = read_json(&month_file(root.path(), month), json!({}));
    assert_eq!(fs::read(month_file(root.path(), month)).unwrap(), bytes);
    assert_eq!(
        retained["calendars"]["calendar"]["events"],
        saved["calendars"]["calendar"]["events"]
    );
    assert_eq!(
        cached_status(&root.path().join("google-settings"))["lastSuccess"],
        success
    );
    assert_recovered(root.path(), month, discovery, success);
}
fn assert_recovered(
    root: &Path,
    month: NaiveDate,
    discovery: impl FnOnce() -> Result<Value, String>,
    success: Value,
) {
    let mut calls = 0;
    sync_month_with(
        root,
        month,
        discovery,
        retry_once(true, Instant::now(), |_, _| {
            calls += 1;
            if calls == 1 {
                return Err(FetchError::Temporary);
            }
            Ok(json!({"events":[],"accessRole":"reader","online":true}))
        }),
    )
    .unwrap();
    assert_eq!(calls, 2);
    let recovered = cached_status(&root.join("google-settings"));
    assert_eq!(recovered["error"], "");
    assert_eq!(recovered["categories"], json!([]));
    assert_ne!(recovered["lastSuccess"], success);
}
#[test]
fn only_remote_transient_reads_with_budget_retry() {
    let mut calls = 0;
    {
        let mut load = retry_once(true, Instant::now(), |uid, _| {
            calls += 1;
            Err(match uid {
                "auth" => FetchError::Authentication,
                "unknown" => FetchError::Other("private fixture".into()),
                _ => FetchError::Temporary,
            })
        });
        for uid in ["auth", "unknown", "first", "second"] {
            assert!(load(uid).is_err());
        }
    }
    assert_eq!(calls, 5);
    for (remote, age) in [(false, 0), (true, 71)] {
        let mut load = retry_once(
            remote,
            Instant::now() - Duration::from_secs(age),
            |_, deadline| {
                assert!(deadline.is_none());
                Err(FetchError::Temporary)
            },
        );
        assert!(load("fixture").is_err());
    }
}
#[test]
fn status_distinguishes_pending_and_disabled_sources() {
    let root = tempfile::tempdir().unwrap();
    let settings = root.path();
    let pending = status_with(settings, true, || {
        Ok(json!({"accounts":[{"id":"account"}],"calendars":[],"pendingDiscovery":true}))
    });
    assert_eq!(pending["configured"], true);
    assert!(pending["error"].as_str().unwrap().contains("discovery"));
    let disabled = status_with(settings, true, || {
        Ok(json!({"accounts":[{"id":"account"}],"calendars":[],"pendingDiscovery":false}))
    });
    assert!(
        disabled["error"]
            .as_str()
            .unwrap()
            .contains("no calendars are enabled")
    );
    let disconnected = status_with(settings, true, || Ok(json!({"accounts":[],"calendars":[]})));
    assert_eq!(disconnected["configured"], false);
}
#[test]
fn empty_first_download_can_be_filled_on_next_local_refresh() {
    let root = tempfile::tempdir().unwrap();
    let month = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
    let discovery = || {
        Ok(
            json!({"accounts":[{"id":"account"}],"calendars":[{"id":"calendar","accountId":"account","name":"Fixture",
                        "accessRole":"unknown"}],"pendingDiscovery":false}),
        )
    };
    sync_month_with(root.path(), month, discovery, |_| {
        Ok(json!({"events":[],"accessRole":"writer","online":true}))
    })
    .unwrap();
    assert_eq!(
        read_month(root.path(), month)["calendars"]["calendar"]["events"],
        json!([])
    );
    sync_month_with(root.path(), month, discovery,
        |_| Ok(json!({"events":[{"raw":"fixture","ical":"fixture"}],"accessRole":"writer","online":true}))).unwrap();
    assert_eq!(
        read_month(root.path(), month)["calendars"]["calendar"]["events"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
