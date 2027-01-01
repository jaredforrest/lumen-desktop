use super::*;

#[path = "cli.rs"]
mod client;
use client::cli;

pub(super) fn check(
    o: &Options,
    environment: &BTreeMap<String, String>,
    guard: &mut ArtifactSecrets,
    email: &str,
) -> Result<()> {
    let token = login(o, environment, guard, email)?;
    let (id, replacement) = edit_item(o, environment, guard, &token)?;
    verify_sync(o, environment, guard, token, (id, replacement))
}

fn login(
    o: &Options,
    environment: &BTreeMap<String, String>,
    guard: &mut ArtifactSecrets,
    email: &str,
) -> Result<String> {
    cli(o, environment, &["config", "server", ORIGIN], None, true)?;
    let session_token = guard.add(cli(
        o,
        environment,
        &[
            "login",
            email,
            "--passwordenv",
            "LUMEN_FIXTURE_PASSWORD",
            "--raw",
        ],
        None,
        true,
    )?)?;
    if session_token.contains('\n') || session_token.is_empty() {
        return Err(fail("Disposable CLI session invalid"));
    }
    let status: Value = serde_json::from_str(&cli(
        o,
        environment,
        &["status"],
        Some(&session_token),
        true,
    )?)?;
    if status["status"] != "unlocked" || status["serverUrl"] != ORIGIN {
        return Err(fail("Disposable CLI login state invalid"));
    }
    Ok(session_token)
}
fn edit_item(
    o: &Options,
    environment: &BTreeMap<String, String>,
    guard: &mut ArtifactSecrets,
    session_token: &str,
) -> Result<(String, String)> {
    let (id, item_password) = create_item(o, environment, guard, session_token)?;
    let mut fetched: Value = serde_json::from_str(&cli(
        o,
        environment,
        &["get", "item", &id],
        Some(session_token),
        true,
    )?)?;
    if fetched["login"]["password"] != item_password {
        return Err(fail("Fetched item password mismatch"));
    }
    let replacement = guard.add(random()?)?;
    fetched["login"]["password"] = json!(replacement);
    let encoded = guard.add(STANDARD.encode(fetched.to_string()))?;
    let edited: Value = serde_json::from_str(&cli(
        o,
        environment,
        &["edit", "item", &id, &encoded],
        Some(session_token),
        true,
    )?)?;
    if edited["login"]["password"] != replacement {
        return Err(fail("Edited item password mismatch"));
    }
    Ok((id, replacement))
}
fn verify_sync(
    o: &Options,
    environment: &BTreeMap<String, String>,
    guard: &mut ArtifactSecrets,
    mut session_token: String,
    (id, replacement): (String, String),
) -> Result<()> {
    cli(o, environment, &["sync"], Some(&session_token), true)?;
    cli(o, environment, &["lock"], Some(&session_token), true)?;
    let status: Value = serde_json::from_str(&cli(o, environment, &["status"], None, true)?)?;
    if status["status"] != "locked" {
        return Err(fail("CLI lock state invalid"));
    }
    cli(o, environment, &["get", "item", &id], None, false)?;
    session_token = guard.add(cli(
        o,
        environment,
        &["unlock", "--passwordenv", "LUMEN_FIXTURE_PASSWORD", "--raw"],
        None,
        true,
    )?)?;
    let retained: Value = serde_json::from_str(&cli(
        o,
        environment,
        &["get", "item", &id],
        Some(&session_token),
        true,
    )?)?;
    if retained["login"]["password"] != replacement {
        return Err(fail("Edited item not retained after unlock"));
    }
    cli(
        o,
        environment,
        &["delete", "item", &id],
        Some(&session_token),
        true,
    )?;
    cli(o, environment, &["sync"], Some(&session_token), true)?;
    verify_deleted(o, environment, &session_token, &id)?;
    cli(o, environment, &["logout"], Some(&session_token), true)?;
    verify_logout(o, environment)
}
fn verify_logout(o: &Options, environment: &BTreeMap<String, String>) -> Result<()> {
    let status: Value = serde_json::from_str(&cli(o, environment, &["status"], None, true)?)?;
    if status["status"] != "unauthenticated" {
        return Err(fail("CLI logout state invalid"));
    }
    Ok(())
}

fn create_item(
    o: &Options,
    environment: &BTreeMap<String, String>,
    guard: &mut ArtifactSecrets,
    session_token: &str,
) -> Result<(String, String)> {
    let mut item: Value = serde_json::from_str(&cli(
        o,
        environment,
        &["get", "template", "item"],
        Some(session_token),
        true,
    )?)?;
    let item_password = guard.add(random()?)?;
    item["name"] = json!("Disposable fixture item");
    item["type"] = json!(1);
    item["login"] = json!({"username":"disposable-user","password":item_password,"totp":null,
            "uris":[{"uri":"https://example.invalid","match":null}]});
    let encoded = guard.add(STANDARD.encode(item.to_string()))?;
    let created: Value = serde_json::from_str(&cli(
        o,
        environment,
        &["create", "item", &encoded],
        Some(session_token),
        true,
    )?)?;
    let id = created["id"]
        .as_str()
        .ok_or("Created item ID missing")?
        .to_owned();
    if created["login"]["password"] != item_password {
        return Err(fail("Created item password mismatch"));
    }
    Ok((id, item_password))
}

fn verify_deleted(
    o: &Options,
    environment: &BTreeMap<String, String>,
    session_token: &str,
    id: &str,
) -> Result<()> {
    let listed: Value = serde_json::from_str(&cli(
        o,
        environment,
        &["list", "items"],
        Some(session_token),
        true,
    )?)?;
    if listed
        .as_array()
        .ok_or("Item list invalid")?
        .iter()
        .any(|row| row["id"] == id)
    {
        return Err(fail("Deleted item remains in list"));
    }
    Ok(())
}
