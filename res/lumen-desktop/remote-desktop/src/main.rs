use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, Read};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use url::Url;

const SUPPORTED: &[&str] = &["RDP", "VNC", "SSH", "SFTP", "SPICE", "WWW"];

mod profiles;
use profiles::profiles;
fn quick_uri(address: &str, protocol: &str) -> Result<String, String> {
    if !matches!(protocol, "RDP" | "VNC") {
        return Err("Choose RDP or VNC".into());
    }
    if address.is_empty() || address.len() > 253 || address.chars().any(char::is_whitespace) {
        return Err("Enter a hostname or IP address, with an optional port".into());
    }
    let candidate = format!("{}://{address}", protocol.to_ascii_lowercase());
    let parsed = Url::parse(&candidate).map_err(|_| "Enter a valid hostname or port".to_owned())?;
    if parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || !parsed.path().is_empty()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(
            "Enter only a host and optional port; credentials are requested by the connection app"
                .into(),
        );
    }

    let host = validated_host(&parsed)?;
    Ok(format!(
        "{}://{host}{}",
        protocol.to_ascii_lowercase(),
        parsed
            .port()
            .map(|port| format!(":{port}"))
            .unwrap_or_default()
    ))
}

fn validated_host(parsed: &Url) -> Result<String, String> {
    let host = parsed.host_str().ok_or("Enter a valid hostname")?;
    let host = if host.starts_with('[') {
        host.to_owned()
    } else {
        if !host
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
            || !host
                .bytes()
                .last()
                .is_some_and(|byte| byte.is_ascii_alphanumeric())
            || !host
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
        {
            return Err("Enter a valid hostname".into());
        }
        host.to_owned()
    };
    Ok(host)
}
fn handle(request: &Value) -> Result<Value, String> {
    let action = request
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("list");
    let (rows, files) = profiles();
    if action == "list" {
        return Ok(json!({"connections":rows}));
    }
    let mut command = Command::new("remmina");
    command.args(["--disable-news", "--disable-stats"]);
    match action {
        "connect" | "edit" => {
            let id = request.get("id").and_then(Value::as_str).unwrap_or("");
            let path = files
                .get(id)
                .ok_or("This saved connection is no longer available")?;
            command
                .arg(if action == "connect" {
                    "--connect"
                } else {
                    "--edit"
                })
                .arg(path);
        }
        "quick" => {
            let address = request
                .get("address")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let protocol = request
                .get("protocol")
                .and_then(Value::as_str)
                .unwrap_or("RDP");
            command.arg("--connect").arg(quick_uri(address, protocol)?);
        }
        "new" => {
            command.arg("--new");
        }
        "advanced" => {}
        _ => return Err("Unknown connection action".into()),
    }
    // SAFETY: Only async-signal-safe setsid and errno capture run between fork and exec.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    Ok(json!({"started":true}))
}

fn main() {
    let result = (|| -> Result<Value, String> {
        let mut input = Vec::new();
        std::io::stdin()
            .lock()
            .take(1024 * 1024)
            .read_until(b'\n', &mut input)
            .map_err(|error| error.to_string())?;
        let request: Value = serde_json::from_slice(&input).map_err(|error| error.to_string())?;
        handle(&request)
    })();
    match result {
        Ok(value) => println!("{value}"),
        Err(error) => {
            println!("{}", json!({"error":error}));
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quick_uris_are_exact() {
        assert_eq!(
            quick_uri("example.test:3389", "RDP").unwrap(),
            "rdp://example.test:3389"
        );
        assert_eq!(quick_uri("[::1]:5900", "VNC").unwrap(), "vnc://[::1]:5900");
        for bad in [
            "user:password@example.test",
            "host/path",
            "host/",
            "host?key=value",
            "host;bad",
            "-option",
            "host:99999",
            "host\nother",
        ] {
            assert!(quick_uri(bad, "RDP").is_err(), "{bad}");
        }
    }
}
