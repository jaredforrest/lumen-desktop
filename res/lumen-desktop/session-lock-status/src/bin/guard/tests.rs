use super::*;
#[test]
fn unknown_lock_evidence_is_never_a_release() {
    for response in [
        Reply::Timeout,
        Reply::Unknown,
        Reply::Ok("{}".into()),
        Reply::Ok(
            r#"{"lumen_session_lock":{"available":false,"revision":2,"locked":false,"version":1}}"#
                .into(),
        ),
    ] {
        assert_eq!(lock_state(&response), None)
    }
    for locked in [false, true] {
        let json = serde_json::json!({"lumen_session_lock":{"version":1,"available":true,"revision":9,
                    "locked":locked}});
        assert_eq!(lock_state(&Reply::Ok(json.to_string())), Some(locked));
    }
}
#[test]
fn elapsed_time_alone_is_insufficient() {
    let start = Instant::now();
    for issue in [Fault::Display, Fault::Exhausted] {
        let mut h = History::default();
        assert_eq!(h.observe(Some(issue), start), None);
        assert_eq!(h.observe(Some(issue), start + 30 * SECOND), None);
        assert_eq!(h.observe(Some(issue), start + 31 * SECOND), Some(issue));
    }
}
#[test]
fn changing_failure_and_pid_restart_the_clock() {
    let mut h = History::default();
    let t = Instant::now();
    for (seconds, issue) in [
        (0, Fault::Display),
        (6, Fault::Display),
        (12, Fault::Exhausted),
        (20, Fault::Shell(5)),
        (25, Fault::Shell(5)),
        (26, Fault::Shell(6)),
        (30, Fault::Shell(6)),
    ] {
        assert_eq!(h.observe(Some(issue), t + seconds * SECOND), None);
    }
    assert_eq!(
        h.observe(Some(Fault::Shell(6)), t + 32 * SECOND),
        Some(Fault::Shell(6))
    );
}
#[test]
fn brief_response_interrupts_escalation_and_stable_recovery_clears_history() {
    let mut h = History::default();
    let t = Instant::now();
    let failed = Some(Fault::Display);
    for seconds in [0, 6, 12, 18, 24] {
        assert_eq!(h.observe(failed, t + seconds * SECOND), None);
    }
    h.observe(None, t + 26 * SECOND);
    assert_eq!(h.observe(failed, t + 32 * SECOND), None);
    assert_eq!(h.observe(failed, t + 38 * SECOND), None);
    assert_eq!(h.observe(failed, t + 44 * SECOND), failed);
    for seconds in [46, 48, 50, 52] {
        h.observe(None, t + seconds * SECOND);
    }
    assert!(h.issue.is_none());
}
