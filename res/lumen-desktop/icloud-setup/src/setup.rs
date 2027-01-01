use super::{
    Path, Result, SyncMode, Value, configuration, fs, keyring, parse_ini, private_write, run_sync,
    validate_local_discovery,
};
use keyring::{prompt, save_password, save_password_with, secret_tool};
fn credentials(request: &Value) -> Result<(&str, &str)> {
    let username = request
        .get("email")
        .and_then(Value::as_str)
        .ok_or("Enter a valid account email and app-specific password.")?;
    let password = request
        .get("password")
        .and_then(Value::as_str)
        .ok_or("Enter a valid account email and app-specific password.")?;
    if username.len() > 254
        || username.is_empty()
        || username.bytes().any(|b| b.is_ascii_whitespace())
        || username.split('@').count() != 2
        || username.starts_with('@')
        || username.ends_with('@')
        || password.trim().is_empty()
        || password.len() > 1024
        || password.contains(['\n', '\r'])
    {
        return Err("Enter a valid account email and app-specific password.".into());
    }
    Ok((username, password))
}
pub(super) fn setup_gui(root: &Path, settings: &Path, request: &Value) -> Result<()> {
    let (username, password) = credentials(request)?;
    let config = settings.join("vdirsyncer.conf");
    if config.exists() {
        let ini =
            parse_ini(&fs::read_to_string(&config).map_err(
                |_| "The existing account configuration needs review before changing it.",
            )?);
        let existing = ini
            .get("storage icloud_calendar_remote")
            .and_then(|section| section.get("username"))
            .and_then(|raw| serde_json::from_str::<String>(raw).ok())
            .ok_or("The existing account configuration needs review before changing it.")?;
        if existing != username {
            return Err("Use the existing iCloud account email to update its password. Switching accounts requires a \
                separate migration.".into());
        }
        validate_local_discovery(&config)?;
    }
    let tool = secret_tool().map_err(|_| "The desktop keyring is unavailable.")?;
    save_password_with(username, password.trim(), true)?;
    if !config.exists() {
        private_write(
            &config,
            &configuration(root, settings, username, &tool.to_string_lossy()),
        )?;
    }
    run_sync(settings, SyncMode::QuietDiscovery)
}

pub(super) fn setup(root: &Path, settings: &Path) -> Result<()> {
    if !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        return Err("Account setup requires a local interactive terminal; never send passwords through chat.".into());
    }
    let config = settings.join("vdirsyncer.conf");
    if config.exists() {
        return update_account(&config, settings);
    }
    let tool = secret_tool()?;
    println!(
        "Use an app-specific password from your cloud account sign-in and security settings.\nOnly local read-only \
            calendar and contact mirrors will be created. No remote events or contacts are modified."
    );
    let username = prompt("Lumen Account email: ")?;
    if username.is_empty()
        || username.len() > 254
        || username.contains(['\n', '\r'])
        || !username.contains('@')
    {
        return Err("Enter your Lumen Account email address".into());
    }
    save_password(&username)?;
    private_write(
        &config,
        &configuration(root, settings, &username, &tool.to_string_lossy()),
    )?;
    run_sync(settings, SyncMode::Discover)
}

fn update_account(config: &Path, settings: &Path) -> Result<()> {
    println!("Existing iCloud configuration retained.");
    if prompt("Update the saved app-specific password? [y/N]: ")?.eq_ignore_ascii_case("y") {
        let ini = parse_ini(&fs::read_to_string(config).map_err(|e| e.to_string())?);
        let raw = ini
            .get("storage icloud_calendar_remote")
            .and_then(|s| s.get("username"))
            .ok_or("Saved account is unreadable")?;
        let username: String =
            serde_json::from_str(raw).map_err(|_| "Saved account is unreadable")?;
        save_password(&username)?;
    }
    println!("Finishing discovery and syncing read-only mirrors.");
    return run_sync(settings, SyncMode::Discover);
}
