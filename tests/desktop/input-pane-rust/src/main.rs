//! Real Input Settings pane against a private Sway IPC provider and Nushell adapter.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}

use environment::*;
use provider::Provider;
type Environment = BTreeMap<String, String>;
fn main_inner() -> Result<()> {
    let (launcher, assets) = parse_args()?;
    let assets = fs::canonicalize(assets)?;
    let private = tempfile::tempdir()?;
    let root = private.path();
    let mut envs = launcher_environment(&launcher, root)?;
    let settings = settings_adapter(root, &mut envs)?;
    let server = Provider::start(&root.join("input.sock"))?;
    envs.insert(
        "SWAYSOCK".into(),
        root.join("input.sock").display().to_string(),
    );
    let fixture = scene(root, &assets, &mut envs)?;
    launch(&fixture, root, &envs)?;
    verify(&server, &settings)?;
    println!(
        "PASS actual input pane selected-device scope, supported controls, typed request transport and reversal"
    );
    Ok(())
}
fn main() {
    if let Err(error) = main_inner() {
        eprintln!("input pane: {error}");
        std::process::exit(1)
    }
}
mod environment;
mod provider;
fn settings_adapter(root: &Path, envs: &mut Environment) -> Result<PathBuf> {
    for (name, value) in [
        ("QT_QPA_PLATFORM", "offscreen"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        envs.insert(name.into(), value.into());
    }
    let settings = root.join("settings.json");
    fs::write(&settings, "{\"inputs\":{}}")?;
    let binary = root.join("bin");
    fs::create_dir(&binary)?;
    let adapter = binary.join("lumen-nix-settings");
    fs::write(
        &adapter,
        format!(
            "#!{}\n{}",
            env!("LUMEN_NU"),
            fs::read_to_string(env!("LUMEN_SETTINGS_ADAPTER"))?
        ),
    )?;
    fs::set_permissions(&adapter, fs::Permissions::from_mode(0o755))?;
    envs.insert(
        "LUMEN_NIX_SETTINGS_ACTIVE".into(),
        settings.display().to_string(),
    );
    envs.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            binary.display(),
            envs.get("PATH").cloned().unwrap_or_default()
        ),
    );
    Ok(settings)
}
fn scene(root: &Path, assets: &Path, envs: &mut Environment) -> Result<PathBuf> {
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = root.join("appearance.json");
    fs::write(
        &appearance,
        serde_json::to_string(
            &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{"textScale":1.5}}),
        )?,
    )?;
    envs.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    let fixture = root.join("shell.qml");
    fs::write(
        &fixture,
        include_str!("../fixture.qml").replace(
            "@SHELL_URI@",
            &format!("file://{}", assets.join("shell").display()),
        ),
    )?;
    Ok(fixture)
}
fn verify(server: &Provider, settings: &Path) -> Result<()> {
    let state = server.snapshot();
    if state[1]["libinput"]["natural_scroll"] != "disabled"
        || state[2]["libinput"]["tap"] != "enabled"
    {
        return Err(fail("Input controls were not applied and reversed"));
    }
    let saved: Value = serde_json::from_slice(&fs::read(settings)?)?;
    let entries = saved["inputs"].as_object().ok_or("Missing saved inputs")?;
    if entries.len() != 1
        || entries.values().next().ok_or("Missing touchpad save")?["identity"]["type"] != "touchpad"
    {
        return Err(fail("Saved input profile did not retain only the touchpad"));
    }
    Ok(())
}
fn launch(fixture: &Path, root: &Path, envs: &Environment) -> Result<()> {
    let log = root.join("quickshell.log");
    let output = File::create(&log)?;
    let mut child = Command::new("quickshell")
        .args(["-p", fixture.to_str().ok_or("Invalid fixture path")?])
        .env_clear()
        .envs(envs)
        .stdout(Stdio::from(output.try_clone()?))
        .stderr(Stdio::from(output))
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Err(fail("Input Settings QML timed out"));
        }
        thread::sleep(Duration::from_millis(20));
    };
    let text = fs::read_to_string(&log)?;
    if !status.success()
        || !text.contains("INPUT_SETTINGS_PASS")
        || [
            "INPUT_SETTINGS_FAIL",
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
        ]
        .iter()
        .any(|marker| text.contains(marker))
    {
        return Err(fail(format!("Input Settings pane failed: {text}")));
    }
    Ok(())
}
