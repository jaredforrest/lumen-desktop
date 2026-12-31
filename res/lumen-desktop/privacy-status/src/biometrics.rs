use super::{Value, json};
use std::time::Duration;

const DETAIL: &str = "Enrollment and authentication policy are not assessed. \
    Password authentication remains managed by the host.";

fn biometric_fact(state: &str, value: &str, detail: &str) -> Value {
    json!({"state":state,"value":value,"detail":format!("{detail} {DETAIL}")})
}

pub(super) fn reported_devices(devices: &[String]) -> Option<Value> {
    if devices.len() > 64
        || devices
            .iter()
            .any(|path| path.len() > 256 || !path.starts_with("/net/reactivated/Fprint/Device/"))
    {
        return None;
    }
    let unique = devices.iter().collect::<std::collections::HashSet<_>>();
    if unique.len() != devices.len() {
        return None;
    }
    Some(if devices.is_empty() {
        biometric_fact(
            "unavailable",
            "No reader reported",
            "The active fingerprint provider reports no reader. \
             Other biometric providers are not assessed.",
        )
    } else {
        biometric_fact(
            "reported",
            "Reader reported",
            "The active fingerprint provider reports a reader; \
             this does not establish that biometric unlock is configured or working.",
        )
    })
}

pub(super) async fn biometric_discover_with(
    conn: &zbus::Connection,
    trusted_uid: u32,
) -> Result<Value, String> {
    let bus = zbus::Proxy::new(
        conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    .map_err(|e| e.to_string())?;
    let service = "net.reactivated.Fprint";
    let active: bool = bus
        .call("NameHasOwner", &(service,))
        .await
        .map_err(|e| e.to_string())?;
    if !active {
        return Ok(biometric_fact(
            "unknown",
            "Provider inactive",
            "Fingerprint status is unavailable while its provider is inactive. \
             This check does not start it.",
        ));
    }
    let owner: String = bus
        .call("GetNameOwner", &(service,))
        .await
        .map_err(|e| e.to_string())?;
    if !owner.starts_with(':') {
        return Err("Untrusted provider owner".into());
    }
    let uid: u32 = bus
        .call("GetConnectionUnixUser", &(owner.as_str(),))
        .await
        .map_err(|e| e.to_string())?;
    if uid != trusted_uid {
        return Err("Untrusted provider owner".into());
    }
    let observed = read_devices(conn, &owner).await?;
    let current: String = bus
        .call("GetNameOwner", &(service,))
        .await
        .map_err(|e| e.to_string())?;
    if current != owner {
        return Err("Provider changed".into());
    }
    Ok(observed)
}

async fn read_devices(conn: &zbus::Connection, owner: &str) -> Result<Value, String> {
    let provider = zbus::Proxy::new(
        conn,
        owner,
        "/net/reactivated/Fprint/Manager",
        "net.reactivated.Fprint.Manager",
    )
    .await
    .map_err(|e| e.to_string())?;
    let paths: Vec<zbus::zvariant::OwnedObjectPath> = provider
        .call("GetDevices", &())
        .await
        .map_err(|e| e.to_string())?;
    let devices = paths.iter().map(ToString::to_string).collect::<Vec<_>>();
    reported_devices(&devices).ok_or_else(|| "Invalid reader report".into())
}

async fn biometric_discover() -> Result<Value, String> {
    let conn = zbus::Connection::system()
        .await
        .map_err(|e| e.to_string())?;
    biometric_discover_with(&conn, 0).await
}

pub(super) async fn biometric_status() -> Value {
    tokio::time::timeout(Duration::from_millis(1500), biometric_discover())
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_else(|| {
            biometric_fact(
                "unknown",
                "Unavailable",
                "Fingerprint reader status could not be established.",
            )
        })
}
