use serde_json::{Value, json};
mod wifi;
#[cfg_attr(feature = "desktop-vault", path = "wifi_desktop.rs")]
mod wifi_vault;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, String>;

fn run(args: &[&str], seconds: u32) -> Result<String> {
    let output = Command::new("timeout")
        .arg(seconds.to_string())
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("The service rejected the request".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
fn bluetooth_power(action: &str, path: Option<&str>) -> Result<Value> {
    let mut args = vec!["lumen-bluetooth-power", action];
    if let Some(path) = path {
        args.push(path);
    }
    let output = Command::new("timeout")
        .arg("5")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            "Bluetooth radio control failed".into()
        } else {
            detail
        });
    }
    if action == "status" {
        serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
    } else {
        Ok(Value::Null)
    }
}
fn adapter_path(path: &str) -> bool {
    path.strip_prefix("/org/bluez/hci").is_some_and(|rest| {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return false;
        }
        let tail = &rest[digits..];
        tail.is_empty()
            || tail.strip_prefix("/dev_").is_some_and(|id| {
                id.len() == 17 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'_')
            })
    })
}
fn bluetooth(action: &str, path: &str) -> Result<Value> {
    if !adapter_path(path) {
        return Err("Invalid Bluetooth device".into());
    }
    match action {
        "bluetooth-on" | "bluetooth-off" => {
            if action == "bluetooth-on" {
                bluetooth_power("prepare", Some(path))?;
            }
            run(&["busctl","--system","call","org.bluez",path,"org.freedesktop.DBus.Properties","Set","ssv",
                    "org.bluez.Adapter1","Powered","b",if action=="bluetooth-on"{"true"}else{"false"}],12)
                .map_err(|_|"Bluetooth could not complete the request. Check that the device is on and in range."
                        .to_owned())?;
        }
        "bluetooth-connect" | "bluetooth-disconnect" => {
            run(&["busctl","--system","call","org.bluez",path,"org.bluez.Device1",if action=="bluetooth-connect"{
                        "Connect"}else{"Disconnect"}],12)
                .map_err(|_|"Bluetooth could not complete the request. Check that the device is on and in range."
                        .to_owned())?;
        }
        _ => return Err("Unknown control".into()),
    }
    Ok(json!({"ok":true}))
}

mod display;
mod wireless;
use display::{brightness, displays};
use wireless::{network_status, wifi_path, wifi_status};
fn power_status() -> Value {
    run(&["lumen-power-status"],4).ok().and_then(|result|serde_json::from_str(&result).ok())
        .unwrap_or_else(||json!({"available":false,"present":false,"percentage":null,"state":"unavailable","low":false,
                    "secondsRemaining":null}))
}
fn main_result(args: &[String]) -> Result<Value> {
    let action = args.first().map(String::as_str).unwrap_or("status");
    match action {
        "wifi-vault-sync" => return wifi_vault::sync(),
        "wifi-vault-retry" => {
            return Ok(wifi_vault::sync().unwrap_or_else(|_| wifi_vault::status()));
        }
        "wifi-vault-status" => return Ok(wifi_vault::status()),
        "wifi-vault-unlock" => return wifi_vault::unlock(),
        "wifi-vault-login" => return wifi_vault::login(),
        _ => {}
    }
    device_action(action, args)
}
fn device_action(action: &str, args: &[String]) -> Result<Value> {
    let path = wifi_path();
    if action.starts_with("wifi-") && wifi::available() {
        return wifi::control(action, args.get(1).map(String::as_str));
    }
    match action {
        "status" => status(path),
        "displays" => displays(),
        "brightness" => brightness(
            args.get(1).ok_or("Missing display bus")?,
            args.get(2).ok_or("Missing brightness value")?,
        ),
        "bluetooth-on" | "bluetooth-off" | "bluetooth-connect" | "bluetooth-disconnect" => {
            bluetooth(action, args.get(1).ok_or("Missing Bluetooth path")?)
        }

        "wifi-connect" | "wifi-disconnect" | "wifi-reconnect" => {
            wireless::control(action, args, path)
        }
        _ => Err("Unknown control".into()),
    }
}
fn main() {
    match main_result(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(value) => println!("{value}"),
        Err(error) => {
            println!("{}", json!({"error":error}));
            std::process::exit(1);
        }
    }
}

fn status(path: Option<PathBuf>) -> Result<Value> {
    if wifi::available() {
        let wireless = wifi::status()?;
        let interface = wireless["interface"].as_str().unwrap_or("").to_owned();
        return Ok(
            json!({"wifi":network_status(wireless,Some(Path::new(&interface))),
                    "bluetoothRadios":bluetooth_power("status",None).unwrap_or(json!({})),"power":power_status()}),
        );
    }
    let wireless =
        wifi_status(path.as_deref()).unwrap_or_else(|_| json!({"available":false,"networks":[]}));
    Ok(
        json!({"wifi":network_status(wireless,path.as_deref()),"bluetoothRadios":bluetooth_power("status",None)?,
                "power":power_status()}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bluetooth_paths_are_restricted() {
        assert!(adapter_path("/org/bluez/hci0"));
        assert!(adapter_path("/org/bluez/hci0/dev_00_11_22_33_44_55"));
        assert!(!adapter_path("/org/bluez/hci0/other"));
    }
}
