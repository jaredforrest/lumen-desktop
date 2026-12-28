use super::adapter::{can_submit, make_room};
use super::http::exact_authority;
use super::*;
fn sample() -> (Job, oneshot::Receiver<bool>) {
    let (tx, rx) = oneshot::channel();
    (
        Job {
            account: "service".into(),
            description: json!({}),
            until: Instant::now() + WINDOW,
            decision: Some(tx),
            challenge: None,
            proof: None,
            phase: "Pending",
        },
        rx,
    )
}
#[test]
fn native_prompts_are_bounded_and_independent() {
    let mut jobs = BTreeMap::new();
    let mut replies = Vec::new();
    let native = json!({"protocol":"native-prompt-v1","workerOptions":{},"review":{}});
    for i in 0..4 {
        assert!(can_submit(&jobs, "root", &native));
        let (mut job, rx) = sample();
        job.account = "root".into();
        job.description = native.clone();
        jobs.insert(i.to_string(), job);
        replies.push(rx);
        assert!(!can_submit(&jobs, "root", &json!({})));
    }
    assert!(!can_submit(&jobs, "root", &native));
    jobs.get_mut("1").unwrap().consume(false).unwrap();
    assert!(!replies[1].try_recv().unwrap());
    assert!(replies[0].try_recv().is_err());
    assert!(can_submit(&jobs, "root", &native));
    assert!(jobs.get_mut("1").unwrap().consume(true).is_err());
}
#[test]
fn history_cannot_block_new_requests_or_evict_pending_work() {
    let mut jobs = BTreeMap::new();
    let mut receivers = Vec::new();
    for i in 0..12 {
        let (job, rx) = sample();
        jobs.insert(i.to_string(), job);
        receivers.push(rx);
    }
    assert!(!make_room(&mut jobs));
    let job = jobs.get_mut("3").unwrap();
    job.decision = None;
    job.phase = "Running";
    job.description = Value::Null;
    assert!(!make_room(&mut jobs));
    jobs.get_mut("3").unwrap().phase = "Completed";
    assert!(make_room(&mut jobs));
    assert_eq!(jobs.len(), 11);
    assert!(!jobs.contains_key("3"));
    assert!(jobs.values().all(Job::pending));
}
#[test]
fn host_and_http2_authority_must_agree() {
    use axum::body::Body;
    for (uri, header, ok) in [
        ("/", None, false),
        ("/", Some("node.test"), true),
        ("https://node.test/", None, true),
        ("https://other.test/", None, false),
        ("https://node.test/", Some("other.test"), false),
        ("https://other.test/", Some("node.test"), false),
    ] {
        let mut req = Request::builder().uri(uri);
        if let Some(h) = header {
            req = req.header("host", h);
        }
        assert_eq!(
            exact_authority(&req.body(Body::empty()).unwrap(), "node.test"),
            ok
        );
    }
}
#[test]
fn exact_peer() {
    let p = Policy {
        domain: "node.test".into(),
        listen: "100.64.0.1:8443".parse().unwrap(),
        phone: "100.64.0.2".parse().unwrap(),
        node: "device".into(),
        owner: 17,
        host: "desktop".into(),
        requester: "test".into(),
        accounts: BTreeMap::new(),
    };
    assert!(p.matches(&json!({"StableID":"device","User":17})));
    for v in [
        json!({"StableID":"other","User":17}),
        json!({"StableID":"device","User":99}),
        json!({"StableID":"device","User":17,"Expired":true}),
    ] {
        assert!(!p.matches(&v))
    }
}
#[test]
fn single_use() {
    let (mut a, mut ra) = sample();
    let (mut b, mut rb) = sample();
    a.consume(true).unwrap();
    assert!(a.consume(true).is_err());
    assert!(ra.try_recv().unwrap());
    assert!(rb.try_recv().is_err());
    b.consume(false).unwrap();
    assert!(!rb.try_recv().unwrap());
    assert!(b.consume(true).is_err());
}
#[test]
fn cancel_and_expire() {
    let (mut a, rx) = sample();
    drop(rx);
    assert!(a.consume(true).is_err());
    let (mut b, _rx) = sample();
    b.until = Instant::now();
    assert!(b.consume(true).is_err());
}
#[test]
fn verified_registration() {
    let web = WebauthnBuilder::new(
        "desktop.test",
        &Url::parse("https://desktop.test:8443").unwrap(),
    )
    .unwrap()
    .build()
    .unwrap();
    let opts = || {
        json!(
            web.start_passkey_registration(Uuid::new_v4(), "test", "test", None)
                .unwrap()
                .0
        )
    };
    let a = opts();
    let b = opts();
    assert_eq!(
        a["publicKey"]["authenticatorSelection"]["userVerification"],
        "required"
    );
    assert_ne!(a["publicKey"]["challenge"], b["publicKey"]["challenge"]);
}
