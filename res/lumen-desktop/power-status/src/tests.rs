use super::*;
fn values() -> Properties {
    Properties {
        present: Some(true),
        supply: Some(true),
        kind: Some(2),
        percentage: Some(42.),
        state: Some(2),
        energy_rate: Some(12.5),
        empty: Some(5400),
        full: Some(1200),
    }
}
#[test]
fn charging_discharging_and_low_status() {
    let mut p = values();
    assert_eq!(normalize(&p).unwrap()["secondsRemaining"], 5400);
    assert!(normalize(&p).unwrap()["chargingWatts"].is_null());
    p.state = Some(1);
    assert_eq!(normalize(&p).unwrap()["secondsRemaining"], 1200);
    assert_eq!(normalize(&p).unwrap()["chargingWatts"], 12.5);
    p.energy_rate = Some(f64::NAN);
    assert!(normalize(&p).unwrap()["chargingWatts"].is_null());
    p.state = Some(2);
    p.percentage = Some(12.);
    assert_eq!(normalize(&p).unwrap()["low"], true);
    p.state = Some(3);
    p.percentage = Some(0.);
    let result = normalize(&p).unwrap();
    assert_eq!(result["state"], "empty");
    assert!(result["secondsRemaining"].is_null());
}
#[test]
fn absent_and_non_supply_hide_percentage() {
    let mut p = values();
    p.present = Some(false);
    assert_eq!(normalize(&p).unwrap()["percentage"], Value::Null);
    p.present = Some(true);
    p.supply = Some(false);
    assert_eq!(normalize(&p).unwrap()["present"], false);
    p.supply = Some(true);
    p.kind = Some(5);
    assert_eq!(normalize(&p).unwrap()["present"], false);
}
#[test]
fn invalid_values_fail_closed() {
    let mut p = values();
    p.percentage = Some(f64::NAN);
    assert!(normalize(&p).is_none());
    p.percentage = Some(101.);
    assert!(normalize(&p).is_none());
    p.percentage = Some(42.);
    p.state = Some(7);
    assert!(normalize(&p).is_none());
    p.state = Some(2);
    p.empty = Some(-1);
    assert!(normalize(&p).is_none());
    p.empty = Some(0);
    assert!(normalize(&p).unwrap()["secondsRemaining"].is_null());
}
