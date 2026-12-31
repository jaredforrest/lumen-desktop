use super::{FOLDER, MARKER, Result, Value, command, fs, json, name, nm, valid};
pub(super) struct Entry {
    pub(super) ssid: String,
    pub(super) key: String,
    pub(super) password: String,
}
pub(super) fn entries() -> Result<Vec<Entry>> {
    let text = command("rbw", &["list", "--fields", "id,folder"], None)?;
    let mut result = Vec::new();
    let mut identities = std::collections::HashSet::new();
    for line in text.lines() {
        let Some((id, folder)) = line.split_once('\t') else {
            continue;
        };
        if folder != FOLDER
            || id.len() != 36
            || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
        {
            continue;
        }
        let raw = command("rbw", &["get", "--raw", id], None)?;
        let item: Value =
            serde_json::from_str(&raw).map_err(|_| "Unable to read a Wi-Fi vault item")?;
        let Some(notes) = item["notes"].as_str().and_then(|s| s.strip_prefix(MARKER)) else {
            continue;
        };
        let metadata: Value = serde_json::from_str(notes)
            .map_err(|_| "A Wi-Fi vault item has invalid network metadata")?;
        let ssid = metadata["ssid"].as_str().unwrap_or("");
        let key = metadata["security"].as_str().unwrap_or("");
        let password = item["data"]["password"].as_str().unwrap_or("");
        if item["id"] != id
            || item["folder"] != FOLDER
            || item["name"] != name(ssid, key)
            || !valid(ssid, key, password)
        {
            return Err(
                "A Wi-Fi vault item is invalid. Correct it in Bitwarden before syncing.".into(),
            );
        }
        if !identities.insert((ssid.to_owned(), key.to_owned())) {
            return Err(
                "Duplicate Wi-Fi vault items need resolving in Bitwarden before syncing.".into(),
            );
        }
        result.push(Entry {
            ssid: ssid.into(),
            key: key.into(),
            password: password.into(),
        });
    }
    Ok(result)
}
pub(super) struct Profile {
    uuid: String,
    pub(super) ssid: String,
    pub(super) key: String,
    pub(super) password: String,
}
fn property(uuid: &str, key: &str) -> Result<String> {
    nm(&[
        "--escape",
        "no",
        "--show-secrets",
        "--get-values",
        key,
        "connection",
        "show",
        "uuid",
        uuid,
    ])
    .map(|s| s.strip_suffix('\n').unwrap_or(&s).to_owned())
}
pub(super) fn profiles() -> Result<Vec<Profile>> {
    let text = nm(&["--terse", "--fields", "UUID,TYPE", "connection", "show"])?;
    let mut result = Vec::new();
    for line in text.lines() {
        let Some((uuid, kind)) = line.split_once(':') else {
            continue;
        };
        if kind != "802-11-wireless" {
            continue;
        }
        let ssid = property(uuid, "802-11-wireless.ssid")?;
        let key = property(uuid, "802-11-wireless-security.key-mgmt").unwrap_or_default();
        if !["wpa-psk", "sae"].contains(&key.as_str()) {
            continue;
        }
        let password = property(uuid, "802-11-wireless-security.psk").unwrap_or_default();
        result.push(Profile {
            uuid: uuid.into(),
            ssid,
            key,
            password,
        });
    }
    Ok(result)
}
pub(super) fn cache(profile: &Profile, password: &str) -> Result<()> {
    // The interactive editor accepts its commands over stdin. Never pass a PSK in argv.
    command(
        "nmcli",
        &["--wait", "10", "connection", "edit", "uuid", &profile.uuid],
        Some(&format!(
            "set 802-11-wireless-security.psk {password}\nsave persistent\nquit\n"
        )),
    )?;
    if property(&profile.uuid, "802-11-wireless-security.psk")? != password {
        return Err(
            "NetworkManager did not save the vault password. Existing connection was left active."
                .into(),
        );
    }
    Ok(())
}
pub(super) fn add(entry: &Entry) -> Result<()> {
    let metadata = json!({"ssid":entry.ssid,"security":entry.key});
    command(
        "rbw",
        &[
            "add",
            "--folder",
            FOLDER,
            "--",
            &name(&entry.ssid, &entry.key),
        ],
        Some(&format!("{}\n{MARKER}{metadata}\n", entry.password)),
    )?;
    Ok(())
}

pub(super) fn create_cache(entry: &Entry) -> Result<()> {
    // Create an inactive cache profile; do not switch or reconnect the radio.
    let identity = fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map_err(|_| "Unable to identify the new offline Wi-Fi cache profile")?;
    let uuid = identity.trim();
    if uuid.len() != 36 || !uuid.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return Err("Unable to identify the new offline Wi-Fi cache profile".into());
    }
    nm(&[
        "connection",
        "add",
        "type",
        "wifi",
        "connection.uuid",
        uuid,
        "con-name",
        &name(&entry.ssid, &entry.key),
        "ssid",
        &entry.ssid,
        "wifi-sec.key-mgmt",
        &entry.key,
        "connection.autoconnect",
        "no",
    ])?;
    let profile = Profile {
        uuid: uuid.into(),
        ssid: entry.ssid.clone(),
        key: entry.key.clone(),
        password: String::new(),
    };
    cache(&profile, &entry.password)?;
    nm(&[
        "connection",
        "modify",
        "uuid",
        uuid,
        "connection.autoconnect",
        "yes",
    ])?;
    Ok(())
}
