use super::*;
use std::cell::RefCell;
#[test]
fn global_parameters_are_read_only() {
    let root = fixture();
    for name in PARAMETERS {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "1\n").unwrap();
    }
    let values = parameters(&root).unwrap();
    assert!(values.values().all(|value| value.as_deref() == Some("1")));
    for name in PARAMETERS {
        assert_eq!(fs::read_to_string(root.join(name)).unwrap(), "1\n");
    }
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn parser_receives_fixed_stdin_and_rejects_diagnostics() {
    let observed = RefCell::new(Vec::new());
    let output = execute_with(
        "/usr/sbin/apparmor_parser",
        "--add",
        "fixed profile",
        |args, input| {
            observed
                .borrow_mut()
                .push((args.to_vec(), input.to_owned()));
            Ok(ProcessResult {
                status: 0,
                stdout: String::new(),
                stderr: String::new(),
            })
        },
    )
    .unwrap();
    assert!(output.is_empty());
    assert_eq!(
        observed.into_inner(),
        vec![(
            vec!["--non-interactive", "/usr/sbin/apparmor_parser", "--add"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            "fixed profile".into()
        )]
    );
    assert!(
        execute_with("parser", "--add", "fixed", |_, _| Ok(ProcessResult {
            status: 0,
            stdout: String::new(),
            stderr: "warning".into()
        }))
        .is_err()
    );
    assert!(
        execute_with("parser", "--add", "fixed", |_, _| Ok(ProcessResult {
            status: 1,
            stdout: String::new(),
            stderr: "syntax rejection".into()
        }))
        .unwrap_err()
        .contains("syntax rejection")
    );
}
#[test]
fn cleanup_reconciles_kernel_state_after_interruption() {
    let calls = RefCell::new(Vec::new());
    let mut states = [true, false].into_iter();
    cleanup_policy(
        "name",
        "fixed",
        true,
        |_| Ok(states.next().unwrap()),
        |operation, text| {
            calls
                .borrow_mut()
                .push((operation.to_owned(), text.to_owned()));
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(
        calls.into_inner(),
        vec![("--remove".into(), "fixed".into())]
    );
    cleanup_policy(
        "name",
        "fixed",
        false,
        |_| panic!("untouched profile queried"),
        |_, _| panic!("untouched profile changed"),
    )
    .unwrap();
    assert!(cleanup_policy("name", "fixed", true, |_| Ok(true), |_, _| Ok(())).is_err());
}
#[test]
fn interrupted_record_publication_keeps_previous_receipt() {
    let root = fixture();
    let record = json!({"attempted":true,"loaded":false});
    save_record_with(&root, &record, |from, to| fs::rename(from, to)).unwrap();
    assert!(
        save_record_with(&root, &json!({"attempted":true,"loaded":true}), |_, _| Err(
            io::Error::other("synthetic interruption")
        ))
        .is_err()
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(root.join("result.json")).unwrap()).unwrap(),
        record
    );
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn loaded_profile_count_is_exact() {
    assert!(!loaded_from_output("name", "other (enforce)\n").unwrap());
    assert!(loaded_from_output("name", "name (unconfined)\n").unwrap());
    assert!(loaded_from_output("name", "name (unconfined)\nname (enforce)\n").is_err());
}
