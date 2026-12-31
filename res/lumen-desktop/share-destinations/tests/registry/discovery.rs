use super::*;
#[test]
fn two_actual_endpoints_independent_and_offline() {
    let f = Fixture::new();
    let a = f.provider("first", "ready");
    let b = f.provider("second", "offline");
    let rows = listing(&[a, b]);
    assert_eq!(rows["destinations"][0]["state"], "ready");
    assert_eq!(rows["destinations"][1]["state"], "offline");
    assert_ne!(
        rows["destinations"][0]["fingerprint"],
        rows["destinations"][1]["fingerprint"]
    );
    assert!(!f.request_exists("first"));
}
#[test]
fn cancellation_preserves_literal_selection_and_original() {
    let f = Fixture::new();
    let p = f.provider("first", "ready");
    let req = f.request(&p);
    assert_eq!(invoke(&[p], &req).unwrap()["state"], "cancelled");
    let got: Value =
        serde_json::from_slice(&fs::read(f.root.path().join("first.request")).unwrap()).unwrap();
    assert_eq!(got["files"][0]["path"], f.file.to_str().unwrap());
    assert_eq!(fs::read(&f.file).unwrap(), b"Original synthetic bytes");
    assert!(!f.root.path().join("no-command").exists());
}
#[test]
fn declared_outcomes_are_explicit() {
    for state in ["completed", "opened", "offline", "error"] {
        let f = Fixture::new();
        let p = f.provider("first", "ready");
        f.config(&p, |c| {
            c["outcome"] =
                json!(json!({"schema":1,"state":state,"detail":"Synthetic outcome"}).to_string())
        });
        assert_eq!(
            invoke(std::slice::from_ref(&p), &f.request(&p)).unwrap()["state"],
            state
        );
    }
}
#[test]
fn going_offline_refuses_before_dispatch() {
    let f = Fixture::new();
    let p = f.provider("first", "ready");
    let r = f.request(&p);
    f.config(&p, |c| {
        let mut a: Value = serde_json::from_str(c["advertisement"].as_str().unwrap()).unwrap();
        a["state"] = json!("offline");
        c["advertisement"] = json!(a.to_string());
    });
    assert_eq!(invoke(&[p], &r).unwrap()["state"], "offline");
    assert!(!f.request_exists("first"));
}
fn changed(field: &str) {
    let f = Fixture::new();
    let p = f.provider("first", "ready");
    let r = f.request(&p);
    f.config(&p, |c| {
        let mut a: Value = serde_json::from_str(c["advertisement"].as_str().unwrap()).unwrap();
        a[field] = json!("changed");
        c["advertisement"] = json!(a.to_string())
    });
    assert!(
        invoke(&[p], &r)
            .unwrap_err()
            .contains("Destination changed")
    );
    assert!(!f.request_exists("first"));
}
#[test]
fn changed_advertisement_does_not_retarget() {
    changed("label")
}
#[test]
fn generation_change_same_label_readiness_refuses() {
    changed("generation")
}
#[test]
fn replaced_and_symlink_refuse() {
    for link in [false, true] {
        let f = Fixture::new();
        let p = f.provider("first", "ready");
        let r = f.request(&p);
        let old = f.file.with_extension("original");
        fs::rename(&f.file, &old).unwrap();
        if link {
            symlink(&old, &f.file).unwrap()
        } else {
            fs::write(&f.file, "replacement").unwrap()
        }
        assert!(invoke(&[p], &r).is_err());
        assert!(!f.request_exists("first"));
        assert_eq!(fs::read(old).unwrap(), b"Original synthetic bytes");
    }
}
#[test]
fn malformed_selection_is_refused() {
    let f = Fixture::new();
    let p = f.provider("first", "ready");
    for value in [
        json!({"path":"relative","device":"1","inode":"2"}),
        json!({"path":f.file,"device":true,"inode":"2"}),
        json!({"path":f.file,"device":"18446744073709551616","inode":"2"}),
        json!({"path":f.file,"device":"01","inode":"2"}),
        json!({"path":f.file,"device":"1","inode":"2","extra":1}),
    ] {
        let parsed = serde_json::from_value::<File>(value);
        assert!(parsed.is_err() || selection(&[parsed.unwrap()]).is_err())
    }
    assert!(selection(&[]).is_err());
    let r = f.request(&p);
    let mut repeated = r.files;
    let copy: File = serde_json::from_str(&serde_json::to_string(&repeated[0]).unwrap()).unwrap();
    repeated.push(copy);
    assert!(selection(&repeated).is_err());
}
#[test]
fn malformed_advertisements_fail_independently() {
    let f = Fixture::new();
    let p = f.provider("first", "ready");
    let base = json!({"schema":1,"generation":"epoch","label":"Fixture","state":"ready","detail":"Choose",
            "actions":["files"]});
    for (field, value) in [
        ("schema", json!(true)),
        ("label", json!("bad\nlabel")),
        ("state", json!(9)),
        ("generation", json!("")),
        ("command", json!(["sh"])),
    ] {
        let mut a = base.clone();
        a[field] = value;
        f.config(&p, |c| c["advertisement"] = json!(a.to_string()));
        assert!(describe(&p).is_err(), "{field}");
    }
    let mut a = base;
    a.as_object_mut().unwrap().remove("generation");
    f.config(&p, |c| c["advertisement"] = json!(a.to_string()));
    assert!(describe(&p).is_err());
}
