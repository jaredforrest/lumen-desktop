use super::*;
use serde_json::json;

#[test]
fn reject_unsupported_and_incomplete_state() {
    let valid = json!({"available":true,"version":1,"revision":7,"locked":false});
    assert!(!decode(valid.clone()).unwrap().locked);
    for (key, value) in [
        ("available", json!(false)),
        ("version", json!(2)),
        ("revision", json!(-1)),
        ("locked", json!(0)),
        ("revision", Value::Null),
    ] {
        let mut v = valid.clone();
        v[key] = value;
        assert!(decode(v).is_err());
    }
}

#[test]
fn duplicate_tick_cannot_create_a_release() {
    let open = Snapshot {
        version: 1,
        available: true,
        locked: false,
        revision: 0,
    };
    let locked = Snapshot {
        locked: true,
        revision: 1,
        ..open
    };
    let abandoned = Snapshot {
        revision: 2,
        ..locked
    };
    let released = Snapshot {
        revision: 3,
        ..open
    };
    assert_eq!(crate::transitions(open, locked).unwrap(), [true]);
    assert!(crate::transitions(locked, locked).unwrap().is_empty());
    assert!(crate::transitions(locked, abandoned).unwrap().is_empty());
    assert_eq!(crate::transitions(abandoned, released).unwrap(), [false]);
    assert_eq!(crate::transitions(open, released).unwrap(), [true, false]);
    assert!(crate::transitions(locked, open).is_err());
    assert!(
        crate::transitions(
            locked,
            Snapshot {
                locked: false,
                ..locked
            }
        )
        .is_err()
    );
}

#[tokio::test]
async fn bound_frame_before_allocation() {
    let (mut tx, mut rx) = UnixStream::pair().unwrap();
    tx.write_all(MAGIC).await.unwrap();
    tx.write_all(&u32::MAX.to_ne_bytes()).await.unwrap();
    tx.write_all(&GET_VERSION.to_ne_bytes()).await.unwrap();
    assert_eq!(
        read(&mut rx).await.unwrap_err().kind(),
        ErrorKind::InvalidData
    );
}
