//! Existing NetworkManager facts; this probe never starts or configures a network.
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env,
    io::{self, Read},
    time::Duration,
};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

fn field<T: TryFrom<OwnedValue>>(items: &HashMap<String, OwnedValue>, key: &str) -> Option<T> {
    items.get(key)?.try_clone().ok()?.try_into().ok()
}

fn normalize(
    manager: &HashMap<String, OwnedValue>,
    device: &HashMap<String, OwnedValue>,
) -> Option<Value> {
    if field::<bool>(device, "Managed")? == false {
        return None;
    }
    if !field::<bool>(manager, "WirelessEnabled")?
        || !field::<bool>(manager, "WirelessHardwareEnabled")?
    {
        return Some(json!({"phase":"disabled","connectivity":"unknown"}));
    }
    let phase = device_phase(field::<u32>(device, "State")?)?;
    let mut connectivity = "unknown";
    if phase == "connected"
        && field::<bool>(manager, "ConnectivityCheckAvailable").unwrap_or(false)
        && field::<bool>(manager, "ConnectivityCheckEnabled").unwrap_or(false)
    {
        connectivity = ip_connectivity(device)?;
    }
    Some(json!({"phase":phase,"connectivity":connectivity}))
}

fn ip_connectivity(device: &HashMap<String, OwnedValue>) -> Option<&'static str> {
    let v4 = field::<u32>(device, "Ip4Connectivity").unwrap_or(0);
    let v6 = field::<u32>(device, "Ip6Connectivity").unwrap_or(0);
    if v4 > 4 || v6 > 4 {
        return None;
    }
    let connectivity = if v4 == 4 || v6 == 4 {
        "full"
    } else if v4 == 2 || v6 == 2 {
        "portal"
    } else if v4 == 3 || v6 == 3 {
        "limited"
    } else if v4 == 1 && v6 == 1 {
        "none"
    } else {
        "unknown"
    };
    Some(connectivity)
}
mod provider;
use provider::report;
fn merge(mut wireless: Value, report: Option<Value>) -> Value {
    if !wireless.is_object() {
        wireless = json!({});
    }
    let available = wireless["available"].as_bool().unwrap_or(false);
    let state = wireless["state"].as_str().unwrap_or("UNKNOWN");
    let phase = match state {
        "COMPLETED" => "connected",
        "DISCONNECTED" | "INACTIVE" => "disconnected",
        "INTERFACE_DISABLED" => "disabled",
        "SCANNING" | "ASSOCIATING" | "ASSOCIATED" | "AUTHENTICATING" | "4WAY_HANDSHAKE"
        | "GROUP_HANDSHAKE" => "associating",
        _ => "unknown",
    };
    wireless["controlAvailable"] = json!(available);
    wireless["phase"] = json!(if available {
        phase
    } else {
        "service-unavailable"
    });
    wireless["connectivity"] = json!("unknown");
    wireless["statusSource"] = json!(if available {
        "supplicant"
    } else {
        "unavailable"
    });
    if let Some(report) = report {
        for (target, source) in [
            ("phase", "phase"),
            ("connectivity", "connectivity"),
            ("statusSource", "source"),
            ("interface", "interface"),
        ] {
            wireless[target] = report[source].clone();
        }
    }
    wireless
}

#[tokio::main]
async fn main() {
    let mut input = String::new();
    let _ = io::stdin().take(65537).read_to_string(&mut input);
    let wireless =
        serde_json::from_str(&input).unwrap_or_else(|_| json!({"available":false,"networks":[]}));
    let interface = env::args().nth(1);
    let report = tokio::time::timeout(Duration::from_secs(3), report(interface.as_deref()))
        .await
        .ok()
        .and_then(Result::ok)
        .flatten();
    println!("{}", merge(wireless, report));
}

#[cfg(test)]
mod tests;
fn device_phase(state: u32) -> Option<&'static str> {
    let phase = match state {
        40 | 50 | 60 => "associating",
        70 | 80 | 90 => "acquiring",
        100 => "connected",
        110 => "disconnecting",
        30 | 120 => "disconnected",
        20 => "unavailable",
        0 | 10 => return None,
        _ => return None,
    };
    Some(phase)
}
