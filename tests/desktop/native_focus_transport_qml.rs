//! Real production QML transport with owned disposable stdio fault providers.
mod focus_transport_checks;
use focus_transport_checks::{save_artifacts, verify_status};
mod private_qml_root;
use std::{
    env, fs,
    io::Read,
    os::unix::{
        fs::{PermissionsExt, symlink},
        process::CommandExt,
    },
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
mod owned_focus_providers;
use owned_focus_providers::{Subreaper, reap_providers};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
use std::path::Path;
#[test]
fn native_focus_transport() {
    let _subreaper = Subreaper::new().expect("Owned provider subreaper unavailable");
    let source = PathBuf::from(file!()).canonicalize().unwrap();
    let repo = source.parent().unwrap().parent().unwrap().parent().unwrap();
    let component = env::var_os("LUMEN_NATIVE_FOCUS_COMPONENT")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo.join("res/lumen-desktop/shell/ApplicationLifecycleState.qml"));
    let modes = env::var("LUMEN_NATIVE_FOCUS_MODES")
        .unwrap_or_else(|_| "success,malformed,unavailable,wrong-id,stall,exit".into());
    for mode in modes.split(',') {
        let root = private_qml_root::create().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let result = exercise(&root, &component, mode);
        fs::remove_dir_all(&root).unwrap();
        result.unwrap();
    }
}
fn prepare(root: &Path, component: &Path) -> Result<()> {
    fs::copy(&component, root.join("ApplicationLifecycleState.qml"))?;
    fs::write(
        root.join("shell.qml"),
        include_str!("native_focus_transport_fixture.qml"),
    )?;
    for name in ["bin", "runtime", "home"] {
        fs::create_dir(root.join(name))?;
        fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700))?;
    }
    symlink(
        env::var("LUMEN_NATIVE_FOCUS_STUB")?,
        root.join("bin/lumen-application-lifecycle"),
    )?;
    Ok(())
}
fn spawn(root: &Path, mode: &str) -> Result<std::process::Child> {
    let child = Command::new("quickshell")
        .arg("-p")
        .arg(&root)
        .process_group(0)
        .env("HOME", root.join("home"))
        .env("XDG_RUNTIME_DIR", root.join("runtime"))
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("QT_QPA_PLATFORMTHEME", "")
        .env("QT_QUICK_BACKEND", "software")
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("QT_ACCESSIBILITY", "0")
        .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0")
        .env("NO_AT_BRIDGE", "1")
        .env("GTK_A11Y", "none")
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/no-system", root.display()),
        )
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}/no-session", root.display()),
        )
        .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
        .env("PIPEWIRE_REMOTE", "no-pipewire")
        .env(
            "PATH",
            format!("{}:{}", root.join("bin").display(), env::var("PATH")?),
        )
        .env("LUMEN_NATIVE_FOCUS_ROOT", &root)
        .env("LUMEN_NATIVE_FOCUS_MODE", mode)
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env_remove("AT_SPI_BUS_ADDRESS")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    Ok(child)
}
fn exercise(root: &Path, component: &Path, mode: &str) -> Result<()> {
    prepare(root, component)?;
    let mut child = spawn(root, mode)?;
    let capture = |mut pipe: Box<dyn Read + Send>| {
        thread::spawn(move || {
            let mut data = Vec::new();
            pipe.by_ref()
                .take(1024 * 1024)
                .read_to_end(&mut data)
                .map(|_| data)
        })
    };
    let stdout = capture(Box::new(child.stdout.take().unwrap()));
    let stderr = capture(Box::new(child.stderr.take().unwrap()));
    let end = Instant::now() + Duration::from_secs(7);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() > end {
            child.kill()?;
            break child.wait()?;
        }
        thread::sleep(Duration::from_millis(10));
    };
    // The shell can exit before its final worker. Adopt that exact
    // recorded child and reap it ourselves, independent of sandbox PID 1.
    let _ = child.wait();
    let teardown = reap_providers(&root, child.id());
    let stdout = stdout.join().unwrap()?;
    let stderr = stderr.join().unwrap()?;
    let log = format!(
        "{}\n{}",
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(&stderr)
    );
    save_artifacts(root, mode, &log)?;
    teardown?;
    verify_status(root, mode, status, &log)
}
