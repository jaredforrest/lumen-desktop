use super::*;
fn props(items: &[(&str, OwnedValue)]) -> HashMap<String, OwnedValue> {
    items
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.try_clone().unwrap()))
        .collect()
}
#[test]
fn managed_wifi_phase_and_connectivity() {
    let manager = props(&[
        ("WirelessEnabled", OwnedValue::from(true)),
        ("WirelessHardwareEnabled", OwnedValue::from(true)),
        ("ConnectivityCheckAvailable", OwnedValue::from(true)),
        ("ConnectivityCheckEnabled", OwnedValue::from(true)),
    ]);
    let device = props(&[
        ("Managed", OwnedValue::from(true)),
        ("State", OwnedValue::from(100_u32)),
        ("Ip4Connectivity", OwnedValue::from(4_u32)),
        ("Ip6Connectivity", OwnedValue::from(2_u32)),
    ]);
    assert_eq!(
        normalize(&manager, &device).unwrap()["connectivity"],
        "full"
    );
    let mut disabled = props(&[
        ("WirelessEnabled", OwnedValue::from(false)),
        ("WirelessHardwareEnabled", OwnedValue::from(true)),
    ]);
    assert_eq!(normalize(&disabled, &device).unwrap()["phase"], "disabled");
    disabled.insert("WirelessEnabled".into(), OwnedValue::from(true));
    let unmanaged = props(&[("Managed", OwnedValue::from(false))]);
    assert!(normalize(&disabled, &unmanaged).is_none());
}
#[test]
fn supplicant_fallback_and_report_merge() {
    let fallback = merge(
        json!({"available":true,"state":"SCANNING","name":"Fixture"}),
        None,
    );
    assert_eq!(fallback["phase"], "associating");
    assert_eq!(fallback["statusSource"], "supplicant");
    let result = merge(
        fallback,
        Some(
            json!({"phase":"connected","connectivity":"portal","source":"network-manager","interface":"wlan0"}),
        ),
    );
    assert_eq!(result["connectivity"], "portal");
    assert_eq!(result["statusSource"], "network-manager");
}
