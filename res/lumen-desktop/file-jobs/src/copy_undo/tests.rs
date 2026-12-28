use super::*;
fn setup() -> PathBuf {
    let root = std::env::temp_dir().join(format!("copy-undo-unit-{}", uuid().unwrap()));
    fs::create_dir(&root).unwrap();
    root
}
#[test]
fn private_publication_capture_does_not_adopt_later_edits() {
    let root = setup();
    let stage = root.join("staging");
    let target = root.join("published");
    fs::write(&stage, b"before").unwrap();
    let record = Record::for_publication(&stage, &target).unwrap();
    fs::rename(stage, &target).unwrap();
    fs::write(&target, b"edited").unwrap();
    assert!(record.published().is_err());
    assert_eq!(fs::read(&target).unwrap(), b"edited");
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn rename_comparison_retains_sampled_uid_and_gid() {
    use std::os::unix::fs::MetadataExt;
    let root = setup();
    let destination = root.join("copied");
    fs::write(&destination, b"created").unwrap();
    let record = Record::capture(&destination).unwrap();
    let info = fs::symlink_metadata(&destination).unwrap();
    assert_eq!(
        (record.manifest[0].uid, record.manifest[0].gid),
        (info.uid(), info.gid())
    );
    let mut renamed = record.manifest.clone();
    renamed[0].facts.ctime_ns += 1;
    assert!(same_after_rename(&record.manifest, &renamed));
    renamed[0].uid = renamed[0].uid.wrapping_add(1);
    assert!(!same_after_rename(&record.manifest, &renamed));
    renamed[0].uid = record.manifest[0].uid;
    renamed[0].gid = renamed[0].gid.wrapping_add(1);
    assert!(!same_after_rename(&record.manifest, &renamed));
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn post_claim_change_returns_without_overwrite_or_preserves_recovery() {
    for occupied in [false, true] {
        let root = setup();
        let destination = root.join("copied");
        let trash = root.join("Trash");
        fs::write(&destination, b"created").unwrap();
        let record = Record::capture(&destination).unwrap();
        let outcome = record.undo_inner(
            trash,
            |stage| {
                fs::write(stage.join("data"), b"changed during claim").map_err(message)?;
                if occupied {
                    fs::write(&destination, b"new destination occupant").map_err(message)?;
                }
                Ok(())
            },
            || Ok(()),
            |_, _| Ok(()),
        );
        match outcome {
            Outcome::Refused(error) if !occupied => {
                assert!(error.contains("returned"));
                assert_eq!(fs::read(&destination).unwrap(), b"changed during claim");
            }
            Outcome::Preserved { path, error } if occupied => {
                assert!(error.contains("recoverable"));
                assert_eq!(
                    fs::read(path.as_ref().unwrap()).unwrap(),
                    b"changed during claim"
                );
                assert_eq!(fs::read(&destination).unwrap(), b"new destination occupant");
                assert!(
                    path.as_ref()
                        .unwrap()
                        .parent()
                        .unwrap()
                        .join("RECOVERY.txt")
                        .is_file()
                );
            }
            _ => panic!("Unsafe post-claim outcome"),
        }
        fs::remove_dir_all(root).unwrap();
    }
}
#[test]
fn node_budget_refuses_without_any_recovery_mutation() {
    let root = setup();
    let tree = root.join("tree");
    fs::create_dir(&tree).unwrap();
    for index in 0..MAX_NODES {
        fs::write(tree.join(index.to_string()), b"").unwrap();
    }
    assert!(Record::capture(&tree).is_err());
    assert_eq!(fs::read_dir(&tree).unwrap().count(), MAX_NODES);
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn renamed_trash_reports_the_held_payload_location() {
    let root = setup();
    let destination = root.join("copied");
    let trash = root.join("Trash");
    let renamed = root.join("RenamedTrash");
    fs::write(&destination, b"created").unwrap();
    let record = Record::capture(&destination).unwrap();
    let outcome = record.undo_inner(
        trash.clone(),
        |_| {
            fs::rename(&trash, &renamed).map_err(message)?;
            fs::write(&destination, b"new occupant").map_err(message)?;
            Ok(())
        },
        || Ok(()),
        |_, _| Ok(()),
    );
    match outcome {
        Outcome::Preserved {
            path: Some(path), ..
        } => {
            assert!(path.starts_with(&renamed));
            assert_eq!(fs::read(path).unwrap(), b"created");
            assert_eq!(fs::read(destination).unwrap(), b"new occupant");
        }
        _ => panic!("renamed recovery was not disclosed"),
    }
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn reporting_failure_never_loses_claimed_data() {
    for fail_after_claim in [false, true] {
        let root = setup();
        let destination = root.join("copied");
        fs::write(&destination, b"created").unwrap();
        let record = Record::capture(&destination).unwrap();
        let calls = std::cell::Cell::new(0);
        let outcome = record.undo_inner(
            root.join("Trash"),
            |_| Ok(()),
            || Ok(()),
            |_, _| {
                calls.set(calls.get() + 1);
                if !fail_after_claim || calls.get() > 1 {
                    Err("journal unavailable".into())
                } else {
                    Ok(())
                }
            },
        );
        if fail_after_claim {
            match outcome {
                Outcome::Preserved {
                    path: Some(path), ..
                } => assert_eq!(fs::read(path).unwrap(), b"created"),
                _ => panic!("published data was not retained"),
            }
        } else {
            assert!(matches!(outcome, Outcome::Refused(_)));
            assert_eq!(fs::read(destination).unwrap(), b"created");
        }
        fs::remove_dir_all(root).unwrap();
    }
}
#[test]
fn cancellation_at_entry_or_after_inspection_never_claims_destination() {
    for admission in [1, 2] {
        let root = setup();
        let source = root.join("source");
        let destination = root.join("copied");
        fs::write(&source, b"original").unwrap();
        fs::copy(&source, &destination).unwrap();
        let record = Record::capture(&destination).unwrap();
        let calls = std::cell::Cell::new(0);
        let outcome = record.undo_inner(
            root.join("Trash"),
            |_| panic!("cancelled claim ran"),
            || {
                calls.set(calls.get() + 1);
                if calls.get() == admission {
                    Err("Cancelled".into())
                } else {
                    Ok(())
                }
            },
            |_, _| Ok(()),
        );
        assert!(matches!(outcome,Outcome::Refused(ref error) if error.contains("Cancelled")));
        assert_eq!(fs::read(&destination).unwrap(), b"original");
        assert_eq!(fs::read(&source).unwrap(), b"original");
        fs::remove_dir_all(root).unwrap();
    }
}
