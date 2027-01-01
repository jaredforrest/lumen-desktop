use super::web::{escaped, headers_ok};
use super::*;
fn gate() -> Gate {
    Gate {
        deadline: Instant::now() + WINDOW,
        token: "fixture".into(),
        code: "012345".into(),
        phase: Phase::Pending,
        attempts: 0,
    }
}
fn allow() -> Decision {
    Decision {
        token: "fixture".into(),
        code: "012345".into(),
        choice: "allow".into(),
    }
}
fn policy() -> Policy {
    Policy {
        listen: "100.100.10.1:8000".parse().unwrap(),
        phone: "100.100.10.2".parse().unwrap(),
        node: "node".into(),
        owner: 1,
        requester: "fixture".into(),
        unit: "example.service".into(),
        title: "Example".into(),
        detail: "Test".into(),
    }
}
#[test]
fn immutable_unit_and_address() {
    let mut p = policy();
    assert!(p.valid());
    for bad in [
        "--help.service",
        "../evil.service",
        "evil.timer",
        "foo bar.service",
    ] {
        p.unit = bad.into();
        assert!(!p.valid())
    }
    let mut p = policy();
    p.listen = "0.0.0.0:8080".parse().unwrap();
    assert!(!p.valid());
}
#[test]
fn identity() {
    let p = policy();
    for (node, user, expired, valid) in [
        ("node", 1, false, true),
        ("other", 1, false, false),
        ("node", 2, false, false),
        ("node", 1, true, false),
    ] {
        assert_eq!(
            p.matches(
                &serde_json::to_vec(
                    &serde_json::json!({"Node":{"StableID":node,"User":user,"Expired":expired}})
                )
                .unwrap()
            ),
            valid
        );
    }
    assert!(!p.matches(b"invalid"));
}
#[test]
fn host_origin() {
    let mut h = HeaderMap::new();
    let a = policy().listen;
    h.insert("host", a.to_string().parse().unwrap());
    assert!(headers_ok(&h, a, false));
    assert!(!headers_ok(&h, a, true));
    h.insert("origin", format!("http://{a}").parse().unwrap());
    assert!(headers_ok(&h, a, true));
    h.append("origin", "http://other".parse().unwrap());
    assert!(!headers_ok(&h, a, true));
}
#[test]
fn expiry_and_token() {
    let mut g = gate();
    let mut d = allow();
    d.token.clear();
    assert!(!g.decide(&d, Instant::now()));
    assert_eq!(g.phase, Phase::Pending);
    assert!(!g.decide(&allow(), g.deadline));
    assert_eq!(g.phase, Phase::Expired);
}
#[test]
fn lockout() {
    let mut g = gate();
    let mut d = allow();
    d.code = "12345".into();
    for _ in 0..3 {
        assert!(!g.decide(&d, Instant::now()))
    }
    assert_eq!(g.phase, Phase::Locked);
    assert!(!g.decide(&allow(), Instant::now()));
}
#[test]
fn deny() {
    let mut g = gate();
    let mut d = allow();
    d.choice = "deny".into();
    d.code.clear();
    assert!(g.decide(&d, Instant::now()));
    assert_eq!(g.phase, Phase::Denied);
    assert!(!g.decide(&allow(), Instant::now()));
}
#[test]
fn one_winner() {
    let g = Arc::new(Mutex::new(gate()));
    let workers: Vec<_> = (0..8)
        .map(|_| {
            let g = g.clone();
            std::thread::spawn(move || g.lock().unwrap().decide(&allow(), Instant::now()))
        })
        .collect();
    assert_eq!(
        workers
            .into_iter()
            .filter_map(|w| w.join().unwrap().then_some(()))
            .count(),
        1
    );
    assert_eq!(g.lock().unwrap().phase, Phase::Running);
}
#[test]
fn escaped_text() {
    assert_eq!(escaped("<script>&"), "&lt;script&gt;&amp;")
}

#[test]
fn interrupted_gate_cannot_start_an_action() {
    let broker = Arc::new(Broker {
        policy: policy(),
        gate: Mutex::new(gate()),
    });
    let interrupted = broker.clone();
    let worker = std::thread::spawn(move || {
        let mut gate = interrupted.state().unwrap();
        gate.phase = Phase::Running;
        panic!("interrupted approval update");
    });
    assert!(worker.join().is_err());
    assert!(broker.state().is_err());
    assert!(supervisor::current_phase(&broker, Instant::now()).is_err());
}
