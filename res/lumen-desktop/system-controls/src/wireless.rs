use super::{
    Command, FileTypeExt, Path, PathBuf, PermissionsExt, Result, Stdio, SystemTime, UNIX_EPOCH,
    UnixDatagram, Value, Write, env, fs, json,
};
pub(super) fn wifi_path() -> Option<PathBuf> {
    let mut paths = fs::read_dir("/run/wpa_supplicant")
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect::<Vec<_>>();
    paths.sort();
    paths.into_iter().find(|path| {
        path.file_name().is_some_and(|name| name != "global")
            && fs::metadata(path).is_ok_and(|metadata| metadata.file_type().is_socket())
    })
}
fn wifi_request(path: &Path, command: &str) -> Result<String> {
    let runtime = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let directory = runtime.join(format!("lumen-wifi-{}-{stamp}", std::process::id()));
    fs::create_dir(&directory).map_err(|e| e.to_string())?;
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
        .map_err(|e| e.to_string())?;
    let result = (|| {
        let client = UnixDatagram::bind(directory.join("control")).map_err(|e| e.to_string())?;
        client
            .set_read_timeout(Some(std::time::Duration::from_secs(3)))
            .map_err(|e| e.to_string())?;
        client.connect(path).map_err(|e| e.to_string())?;
        client.send(command.as_bytes()).map_err(|e| e.to_string())?;
        let mut buffer = [0_u8; 65536];
        let count = client.recv(&mut buffer).map_err(|e| e.to_string())?;
        let answer = String::from_utf8_lossy(&buffer[..count]).trim().to_owned();
        if answer.starts_with("FAIL") || answer.starts_with("UNKNOWN") {
            Err("Wi-Fi request failed".into())
        } else {
            Ok(answer)
        }
    })();
    let _ = fs::remove_file(directory.join("control"));
    let _ = fs::remove_dir(&directory);
    result
}
pub(super) fn wifi_status(path: Option<&Path>) -> Result<Value> {
    let Some(path) = path else {
        return Ok(json!({"available":false,"networks":[]}));
    };
    let status_text = wifi_request(path, "STATUS")?;
    let status = status_text
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect::<std::collections::HashMap<_, _>>();
    let networks=wifi_request(path,"LIST_NETWORKS")?.lines().skip(1).filter_map(|line|{
        let fields=line.split('\t').collect::<Vec<_>>();
        (fields.len()>=4).then(||json!({"id":fields[0],"name":fields[1],
                    "connected":fields[3].contains("[CURRENT]") && status.get("wpa_state")==Some(&"COMPLETED")}))
    }).collect::<Vec<_>>();
    Ok(
        json!({"available":true,"state":status.get("wpa_state").copied().unwrap_or("UNKNOWN"),
                "name":status.get("ssid").copied().unwrap_or(""),"networks":networks}),
    )
}
pub(super) fn network_status(mut wireless: Value, path: Option<&Path>) -> Value {
    let mut command = Command::new("timeout");
    command.args(["5", "lumen-network-connectivity"]);
    if let Some(name) = path
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
    {
        command.arg(name);
    }
    let result = (|| -> Result<Value> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        child
            .stdin
            .take()
            .ok_or("Network helper input unavailable")?
            .write_all(wireless.to_string().as_bytes())
            .map_err(|e| e.to_string())?;
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err("Network helper failed".into());
        }
        serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
    })();
    if let Ok(result) = result {
        return result;
    }
    let available = wireless["available"].as_bool().unwrap_or(false);
    wireless["controlAvailable"] = json!(available);
    wireless["phase"] = json!(if available {
        "unknown"
    } else {
        "service-unavailable"
    });
    wireless["connectivity"] = json!("unknown");
    wireless["statusSource"] = json!(if available {
        "supplicant"
    } else {
        "unavailable"
    });
    wireless
}

pub(super) fn control(action: &str, args: &[String], path: Option<PathBuf>) -> Result<Value> {
    match action {
        "wifi-connect" => {
            let id = args.get(1).ok_or("Missing network")?;
            if id.is_empty()
                || !id.bytes().all(|b| b.is_ascii_digit())
                || !wifi_status(path.as_deref())?["networks"]
                    .as_array()
                    .is_some_and(|networks| networks.iter().any(|network| network["id"] == *id))
            {
                return Err("Network is no longer configured".into());
            }
            wifi_request(
                path.as_deref().ok_or("Wi-Fi service unavailable")?,
                &format!("SELECT_NETWORK {id}"),
            )?;
            Ok(json!({"ok":true}))
        }
        "wifi-disconnect" | "wifi-reconnect" => {
            wifi_request(
                path.as_deref().ok_or("Wi-Fi service unavailable")?,
                if action == "wifi-disconnect" {
                    "DISCONNECT"
                } else {
                    "RECONNECT"
                },
            )?;
            Ok(json!({"ok":true}))
        }
        _ => Err("Unknown control".into()),
    }
}
