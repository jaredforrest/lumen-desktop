use super::*;
fn record(pid: u32, app: &str) -> Value {
    json!({"identity":{"pid":pid,"start":10,"device":2,"inode":3},"apps":[app]})
}
fn row(record: &Value) -> Value {
    json!({"appId":record["apps"][0],"instanceIds":[instance(&record["identity"])]})
}
#[test]
fn order_survives_serialization_only_for_exact_surviving_instances() {
    let a = record(2, "a");
    let b = record(3, "b");
    let c = record(4, "c");
    let records = vec![a.clone(), b.clone(), c.clone()];
    let rows = records.iter().map(row).collect::<Vec<_>>();
    let mut history = History::default();
    for app in ["a", "b", "a", "c"] {
        history.promote(app, &rows);
    }
    assert_eq!(history.order(), ["c", "a", "b"]);
    let mut restored = History::from_saved(&history.value(), &records).unwrap();
    restored.prune(&rows);
    assert_eq!(restored, history);
    let mut replacement = b;
    replacement["identity"]["start"] = json!(11);
    restored.prune(&[row(&a), row(&replacement), row(&c)]);
    assert_eq!(restored.order(), ["c", "a"]);
    restored.promote("b", &[row(&replacement)]);
    assert_eq!(restored.order(), ["b", "c", "a"]);
}
#[test]
fn corrupt_duplicate_and_unassociated_witnesses_refuse() {
    let records = vec![record(2, "a")];
    let mut h = History::default();
    h.promote("a", &[row(&records[0])]);
    let valid = h.value();
    let mut changed = valid.clone();
    changed[0]["appId"] = json!("b");
    assert!(History::from_saved(&changed, &records).is_err());
    let mut changed = valid.clone();
    changed[0]["instanceIds"] = json!(["bad"]);
    assert!(History::from_saved(&changed, &records).is_err());
    let mut changed = valid.clone();
    let duplicate = changed[0].clone();
    changed.as_array_mut().unwrap().push(duplicate);
    assert!(History::from_saved(&changed, &records).is_err());
    let mut changed = valid;
    changed[0]["extra"] = json!(true);
    assert!(History::from_saved(&changed, &records).is_err());
}
