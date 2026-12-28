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
            phase: "Pending",
        },
        rx,
    )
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
