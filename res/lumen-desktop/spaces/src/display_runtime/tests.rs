use super::*;
use std::cell::RefCell;

#[test]
fn captured_registration_saves_cohorts_before_dispatch_and_reuses_identity() {
    let root = std::env::temp_dir().join(format!(
        "lumen-display-runtime-test-{}",
        uuid::Uuid::new_v4()
    ));
    let mut policy = Policy::open(root.join("spaces.json")).unwrap();
    let outputs = setup(&mut policy);
    let native = RefCell::new(json!({"version":1,"session":"synthetic","generation":"0",
            "available":false,"separateDisplays":true,"coupled":false,"primary":null}));
    let commands = RefCell::new(Vec::<Value>::new());
    let state_path = policy.path.clone();
    let mut query = |args: &[&str]| -> Result<Value> {
        if args == ["-t", "get_outputs"] {
            return Ok(json!(outputs));
        }
        if args == ["-t", "get_tree"] {
            return Ok(json!({"display_spaces":*native.borrow()}));
        }
        let packet = decode(args)?;
        let saved: Value = serde_json::from_slice(&std::fs::read(&state_path).unwrap()).unwrap();
        assert!(saved["automatic_primary"].is_string());
        assert_eq!(saved["display_cohorts"].as_array().unwrap().len(), 2);
        assert_eq!(packet["expectedGeneration"], native.borrow()["generation"]);
        commands.borrow_mut().push(packet.clone());
        let mut state = native.borrow_mut();
        let next = state["generation"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
            + 1;
        state["generation"] = json!(next.to_string());
        state["available"] = json!(true);
        state["separateDisplays"] = packet["separateDisplays"].clone();
        state["coupled"] = json!(packet["separateDisplays"] == false);
        state["primary"] = packet["primary"].clone();
        Ok(json!([{"success":true}]))
    };
    let desired = json!({"separateDisplays":false});
    let first = synchronize(&mut policy, &mut query, Some(desired.clone())).unwrap();
    assert_eq!(first["applied"], true);
    assert_eq!(commands.borrow().len(), 1);
    assert_eq!(
        commands.borrow()[0]["outputs"][0]["id"],
        "1152921504606846976"
    );
    let before = std::fs::read(&policy.path).unwrap();
    synchronize(&mut policy, &mut query, Some(desired)).unwrap();
    assert_eq!(commands.borrow().len(), 1);
    assert_eq!(std::fs::read(&policy.path).unwrap(), before);
    policy.release();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn rejected_registration_keeps_durable_ids_for_retry() {
    let root =
        std::env::temp_dir().join(format!("lumen-display-retry-test-{}", uuid::Uuid::new_v4()));
    let mut policy = Policy::open(root.join("spaces.json")).unwrap();
    let outputs = vec![
        json!({"id":1,"name":"A","active":true,"rect":{"x":0,"y":0,"width":800,"height":600}}),
    ];
    let workspaces = vec![json!({"id":10,"name":"first","output":"A","visible":true})];
    policy.reconcile(&workspaces, &outputs).unwrap();
    let native = RefCell::new(json!({"version":1,"session":"synthetic","generation":"0",
            "available":false,"separateDisplays":true,"coupled":false,"primary":null}));
    let reject = RefCell::new(true);
    let mut query = |args: &[&str]| -> Result<Value> {
        if args == ["-t", "get_outputs"] {
            return Ok(json!(outputs));
        }
        if args == ["-t", "get_tree"] {
            return Ok(json!({"display_spaces":*native.borrow()}));
        }
        if *reject.borrow() {
            return Ok(json!([{"success":false}]));
        }
        let mut state = native.borrow_mut();
        state["generation"] = json!("1");
        state["available"] = json!(true);
        state["separateDisplays"] = json!(false);
        state["coupled"] = json!(true);
        state["primary"] = json!("A");
        Ok(json!([{"success":true}]))
    };
    assert!(
        synchronize(
            &mut policy,
            &mut query,
            Some(json!({"separateDisplays":false}))
        )
        .is_err()
    );
    let durable = policy.state["display_cohorts"].clone();
    assert!(!durable.as_array().unwrap().is_empty());
    *reject.borrow_mut() = false;
    assert_eq!(
        synchronize(
            &mut policy,
            &mut query,
            Some(json!({"separateDisplays":false}))
        )
        .unwrap()["applied"],
        true
    );
    assert_eq!(policy.state["display_cohorts"], durable);
    policy.release();
    let _ = std::fs::remove_dir_all(root);
}

mod activation;
fn setup(policy: &mut Policy) -> Vec<Value> {
    let outputs = vec![
        json!({"id":1_152_921_504_606_846_976_u64,"name":"A","active":true,"focused":false,
            "rect":{"x":0,"y":0,"width":800,"height":600}}),
        json!({"id":1_152_921_504_606_846_977_u64,"name":"B","active":true,"focused":true,
            "rect":{"x":800,"y":0,"width":800,"height":600}}),
    ];
    let workspaces = vec![
        json!({"id":10,"name":"first","output":"A","visible":true}),
        json!({"id":11,"name":"second","output":"A","visible":false}),
        json!({"id":12,"name":"other","output":"B","visible":true}),
    ];
    policy.reconcile(&workspaces, &outputs).unwrap();
    outputs
}
fn decode(args: &[&str]) -> Result<Value> {
    let command = args.first().ok_or("Missing command")?;
    let payload = command
        .strip_prefix("lumen_window display-spaces configure ")
        .ok_or("Unexpected command")?;
    let bytes = (0..payload.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&payload[index..index + 2], 16).unwrap())
        .collect::<Vec<_>>();
    let packet: Value = serde_json::from_slice(&bytes).unwrap();
    Ok(packet)
}
