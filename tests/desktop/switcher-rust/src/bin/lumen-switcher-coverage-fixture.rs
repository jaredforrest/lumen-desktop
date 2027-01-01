//! Actual switcher function routing with real QObjects; no compositor required.
#[path = "coverage/arguments.rs"]
mod arguments;
#[path = "../../../fixture-support/private_runtime.rs"]
mod private_runtime;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt;
use std::{
    env,
    error::Error,
    fs,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn immutable(path: PathBuf) -> Result<PathBuf> {
    let path = path.canonicalize()?;
    if !path.starts_with("/nix/store") || !path.is_file() {
        return Err("Immutable executable/configuration required".into());
    }
    Ok(path)
}
fn section(source: &str, start: &str, end: &str) -> Result<String> {
    let rest = source
        .split_once(start)
        .ok_or("Production function start missing")?
        .1;
    let body = rest
        .split_once(end)
        .ok_or("Production function boundary missing")?
        .0;
    Ok(format!("{start}{body}"))
}
fn run() -> Result<()> {
    let arguments::Options {
        quickshell,
        source,
        output,
        font,
    } = arguments::parse()?;
    let (production, model) = prepare(&source, &output)?;
    let runtime = private_runtime::PrivateRuntime::new()?;
    let (log, status) = execute(&quickshell, &font, &output, &runtime)?;
    let log = fs::read_to_string(log)?;
    let runtime_ipc_bytes = runtime.verify_log(&log)?;
    check_log(status, &log)?;
    let value = log
        .lines()
        .find_map(|line| {
            line.split_once("SWITCHER_COVERAGE_PASS ")
                .map(|(_, value)| value)
        })
        .ok_or("Missing actual QML result")?;
    let cases: serde_json::Value = serde_json::from_str(value)?;
    if cases.as_array().is_none_or(|rows| rows.len() != 20) {
        return Err("Incomplete actual QML coverage cases".into());
    }
    fs::write(
        output.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"cases":cases,"runtimeIpcBytes":runtime_ipc_bytes,"production":source,
                "quickshell":quickshell,"productionSha256":format!("{:x}",Sha256::digest(production.as_bytes())),
                "modelSha256":format!("{:x}",Sha256::digest(model)),"scope":"Unmodified production identity/\
                command/commit bodies and model; actual offscreen QML with real QObjects. Synthetic broker and \
                desktop-entry resolution; no native/XWayland client or compositor acceptance."}),
        )?,
    )?;
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("Switcher coverage: {error}");
        std::process::exit(1);
    }
}
fn prepare(source: &std::path::Path, output: &std::path::Path) -> Result<(String, Vec<u8>)> {
    fs::create_dir(&output)?;
    let production = fs::read_to_string(source.join("AppSwitcher.qml"))?;
    let model = fs::read(source.join("AppSwitcherModel.js"))?;
    let fixture = include_str!("../../mixed_coverage.qml")
        .replace(
            "__PRODUCTION_IDENTITY__",
            &section(
                &production,
                "function identity(window) {",
                "    function command(action) {",
            )?,
        )
        .replace(
            "__PRODUCTION_COMMAND__",
            &section(
                &production,
                "function command(action) {",
                "    function commit()",
            )?,
        )
        .replace(
            "__PRODUCTION_COMMIT__",
            &section(&production, "function commit(){", "    function status()")?,
        );
    fs::write(output.join("shell.qml"), fixture)?;
    fs::write(output.join("AppSwitcherModel.js"), &model)?;
    Ok((production, model))
}
fn execute(
    quickshell: &std::path::Path,
    font: &std::path::Path,
    output: &std::path::Path,
    runtime: &private_runtime::PrivateRuntime,
) -> Result<(PathBuf, std::process::ExitStatus)> {
    for name in ["home", "config", "cache", "state"] {
        fs::create_dir(output.join(name))?;
        fs::set_permissions(output.join(name), fs::Permissions::from_mode(0o700))?;
    }
    let log = output.join("quickshell.log");
    let file = fs::File::create(&log)?;
    let mut command = Command::new(&quickshell);
    command
        .args(["-p"])
        .arg(output.join("shell.qml"))
        .env_clear();
    command
        .env("LANG", "C.UTF-8")
        .env("HOME", output.join("home"))
        .env("XDG_RUNTIME_DIR", runtime.path())
        .env("XDG_CONFIG_HOME", output.join("config"))
        .env("XDG_CACHE_HOME", output.join("cache"))
        .env("XDG_STATE_HOME", output.join("state"));
    command
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("QT_QUICK_BACKEND", "software")
        .env("QT_QPA_PLATFORMTHEME", "")
        .env("FONTCONFIG_FILE", font)
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}/absent-bus", output.display()),
        )
        .env("NO_AT_BRIDGE", "1")
        .env("GTK_A11Y", "none");
    command
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(file);
    let mut child = command.spawn()?;
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Err("Coverage fixture timed out; child killed and reaped".into());
        }
        thread::sleep(Duration::from_millis(20));
    };
    Ok((log, status))
}
fn check_log(status: std::process::ExitStatus, log: &str) -> Result<()> {
    if !status.success()
        || !log.contains("SWITCHER_COVERAGE_PASS ")
        || log.contains("SWITCHER_COVERAGE_FAILED")
        || log.contains("SWITCHER_COVERAGE_TIMEOUT")
        || log
            .lines()
            .filter(|line| !line.contains("SWITCHER_COVERAGE_PASS "))
            .any(|line| {
                [
                    "WARN",
                    "TypeError",
                    "ReferenceError",
                    "Binding loop",
                    "Failed to start IPC",
                ]
                .iter()
                .any(|marker| line.contains(marker))
            })
    {
        return Err("Actual QML coverage fixture failed; inspect quickshell.log".into());
    }
    Ok(())
}
