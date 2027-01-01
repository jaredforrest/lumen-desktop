#[path = "offscreen_transport.rs"]
mod transport;
use std::{
    env, fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    thread,
    time::{Duration, Instant},
};
unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn prepare(root: &Path, fixture: &str, provider: &str, bin: &str) -> Result<()> {
    let source = Path::new(file!()).canonicalize()?;
    let shell = source
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("res/lumen-desktop/shell");
    fs::write(
        root.join("shell.qml"),
        fixture.replace("LUMEN_ASSETS", &format!("file:{}", shell.display())),
    )?;
    for name in ["runtime", "home", "bin"] {
        fs::create_dir(root.join(name))?;
        fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700))?;
    }
    symlink(env::var(provider)?, root.join("bin").join(bin))?;
    Ok(())
}
pub fn run(
    root: &Path,
    log: &Path,
    fixture: &str,
    provider: &str,
    bin: &str,
    log_key: &str,
) -> Result<std::process::Output> {
    prepare(root, fixture, provider, bin)?;
    let mut command = transport::quickshell(root);
    command
        .args(["-p", root.to_str().unwrap()])
        .env(
            "PATH",
            format!("{}:{}", root.join("bin").display(), env::var("PATH")?),
        )
        .env(log_key, log)
        .env("FONTCONFIG_FILE", env::var("LUMEN_TEST_FONTCONFIG")?);
    let child = command
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}/inert-session", root.display()),
        )
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/inert-system", root.display()),
        )
        .env(
            "PULSE_SERVER",
            format!("unix:{}/inert-audio", root.display()),
        )
        .env("PIPEWIRE_REMOTE", "inert")
        .spawn()?;
    wait(child)
}
fn wait(mut child: std::process::Child) -> Result<std::process::Output> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        if Instant::now() >= deadline {
            unsafe {
                kill(-(child.id() as i32), 9);
            };
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    Ok(child.wait_with_output()?)
}
