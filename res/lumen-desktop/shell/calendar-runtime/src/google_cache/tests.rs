use super::sync::{retry_reads, sync_month_with};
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
        retry_reads(
            true,
            Instant::now(),
            |_| {},
            |_, deadline| {
                attempts += 1;
                assert!(deadline.is_some());
                Err(FetchError::Temporary)
            },
        ),
    );
    assert_eq!(attempts, 3);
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
        retry_reads(
            true,
            Instant::now(),
            |_| {},
            |_, _| {
                calls += 1;
                if calls == 1 {
                    return Err(FetchError::Temporary);
                }
                Ok(json!({"events":[],"accessRole":"reader","online":true}))
            },
        ),
    )
    .unwrap();
    assert_eq!(calls, 2);
    let recovered = cached_status(&root.join("google-settings"));
    assert_eq!(recovered["error"], "");
    assert_eq!(recovered["categories"], json!([]));
    assert_ne!(recovered["lastSuccess"], success);
}
#[test]
fn retries_each_calendar_independently_with_backoff() {
    let start = Instant::now();
    let mut waits = Vec::new();
    let mut calls = Vec::new();
    {
        let mut load = retry_reads(
            true,
            start,
            |delay| waits.push(delay),
            |uid, deadline| {
                calls.push(uid.to_owned());
                let deadline = deadline.unwrap();
                assert!(deadline <= start + Duration::from_secs(85));
                if calls.len() % 3 == 1 {
                    assert_eq!(deadline, start + Duration::from_secs(85));
                } else {
                    assert!(deadline <= Instant::now() + Duration::from_secs(15));
                }
                if calls.len() % 3 == 0 {
                    Ok(json!(uid))
                } else {
                    Err(FetchError::Temporary)
                }
            },
        );
        for uid in ["a", "b"] {
            assert_eq!(load(uid).unwrap(), json!(uid));
        }
    }
    assert_eq!(calls, ["a", "a", "a", "b", "b", "b"]);
    assert_eq!(
        waits,
        [Duration::from_millis(250), Duration::from_secs(1)].repeat(2)
    );
}

#[test]
fn permanent_errors_stop_even_after_a_temporary_failure() {
    let mut calls = 0;
    {
        let mut load = retry_reads(
            true,
            Instant::now(),
            |_| {},
            |uid, _| {
                calls += 1;
                Err(match uid {
                    "auth" if calls == 1 => FetchError::Temporary,
                    "auth" => FetchError::Authentication,
                    _ => FetchError::Other("fixture".into()),
                })
            },
        );
        assert!(matches!(load("auth"), Err(FetchError::Authentication)));
        assert!(matches!(load("unknown"), Err(FetchError::Other(_))));
    }
    assert_eq!(calls, 3);
}

#[test]
fn local_and_late_reads_never_retry() {
    for (remote, age, expected) in [(false, 0, 1), (true, 71, 1), (true, 86, 0)] {
        let mut calls = 0;
        let start = Instant::now() - Duration::from_secs(age);
        let result = retry_reads(
            remote,
            start,
            |_| panic!("unexpected sleep"),
            |_, deadline| {
                calls += 1;
                assert_eq!(deadline.is_some(), remote);
                Err(FetchError::Temporary)
            },
        )("fixture");
        assert!(matches!(result, Err(FetchError::Temporary)));
        assert_eq!(calls, expected);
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

#[test]
fn partial_recovery_keeps_failed_calendar_and_reports_failure() {
    let root = tempfile::tempdir().unwrap();
    let month = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
    let discover = || {
        Ok(json!({
            "accounts":[{"id":"account"}],
            "calendars":[{"id":"a","accountId":"account"},{"id":"b","accountId":"account"}],
            "pendingDiscovery":false
        }))
    };
    let entry = |raw: &str| json!({"events":[{"raw":raw}],"accessRole":"reader","online":true});
    sync_month_with(root.path(), month, discover, |_| Ok(entry("old"))).unwrap();
    let settings = root.path().join("google-settings");
    let before = cached_status(&settings);
    let mut calls = Vec::new();
    let load = retry_reads(
        true,
        Instant::now(),
        |_| {},
        |uid, _| {
            calls.push(uid.to_owned());
            if uid == "b" && calls.len() == 5 {
                Ok(entry("new"))
            } else {
                Err(FetchError::Temporary)
            }
        },
    );
    assert!(sync_month_with(root.path(), month, discover, load).is_err());
    assert_eq!(calls, ["a", "a", "a", "b", "b"]);
    let saved = read_month(root.path(), month);
    assert_eq!(saved["calendars"]["a"]["events"], entry("old")["events"]);
    assert_eq!(saved["calendars"]["b"]["events"], entry("new")["events"]);
    let after = cached_status(&settings);
    assert_eq!(after["categories"], json!(["temporary"]));
    assert_eq!(after["lastSuccess"], before["lastSuccess"]);
    assert!(!after["error"].as_str().unwrap().is_empty());
}
