use super::{
    Duration, FetchError, Instant, NaiveDate, cached_status, json, read_month, retry_reads,
    sync_month_with,
};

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
