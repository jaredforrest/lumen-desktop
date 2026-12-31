//! A read-only UPower aggregate snapshot. Unknown evidence clears the percentage.
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::Duration;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

#[derive(Default)]
struct Properties {
    present: Option<bool>,
    supply: Option<bool>,
    kind: Option<u32>,
    percentage: Option<f64>,
    state: Option<u32>,
    energy_rate: Option<f64>,
    full: Option<i64>,
    empty: Option<i64>,
}

fn unavailable() -> Value {
    json!({"available":false,"present":false,"percentage":null,"state":"unavailable","low":false,
            "secondsRemaining":null})
}

fn normalize(properties: &Properties) -> Option<Value> {
    let present = properties.present?;
    if !present {
        return Some(
            json!({"available":true,"present":false,"percentage":null,"state":"not-present","low":false,
                    "secondsRemaining":null}),
        );
    }
    let kind = properties.kind?;
    let supply = properties.supply?;
    if ![2, 3].contains(&kind) || !supply {
        return Some(
            json!({"available":true,"present":false,"percentage":null,"state":"not-present","low":false,
                    "secondsRemaining":null}),
        );
    }
    battery_status(properties)
}
fn battery_status(properties: &Properties) -> Option<Value> {
    let percentage = properties.percentage?;
    let state = properties.state?;
    if !percentage.is_finite() || !(0.0..=100.0).contains(&percentage) {
        return None;
    }
    let state_name = state_name(state)?;
    let remaining = match state {
        1 => properties.full.unwrap_or(0),
        2 => properties.empty.unwrap_or(0),
        _ => 0,
    };
    if remaining < 0 {
        return None;
    }
    let charging_watts = properties
        .energy_rate
        .filter(|watts| state == 1 && watts.is_finite() && *watts > 0.0);
    Some(
        json!({"available":true,"present":true,"percentage":percentage,"state":state_name,
        "low":matches!(state,2|3|6) && percentage<=20.0,
        "chargingWatts":charging_watts,
        "secondsRemaining":if remaining>0 {Some(remaining)} else {None}}),
    )
}

fn state_name(state: u32) -> Option<&'static str> {
    let state_name = match state {
        0 => "unknown",
        1 => "charging",
        2 => "discharging",
        3 => "empty",
        4 => "charged",
        5 => "pending-charge",
        6 => "pending-discharge",
        _ => return None,
    };
    Some(state_name)
}
mod provider;
use provider::snapshot;
#[tokio::main]
async fn main() {
    let result = tokio::time::timeout(Duration::from_secs(3), snapshot())
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_else(unavailable);
    println!("{result}");
}

#[cfg(test)]
mod tests;
