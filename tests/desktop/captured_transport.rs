#[path = "offscreen_transport.rs"]
mod transport;
use std::{
    env, fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
};
#[path = "offscreen_group.rs"]
mod group;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn prepare(root: &Path, fixture: &str, provider: &str, bin: &str) -> Result<()> {
    let source = Path::new(file!()).canonicalize()?;
    let shell = source
        .ancestors()
        .nth(3)
        .ok_or("missing project directory")?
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
pub struct Capture {
    pub fixture: &'static str,
    pub provider: &'static str,
    pub bin: &'static str,
    pub log_key: &'static str,
    pub marker: &'static str,
}

pub fn run(root: &Path, capture: Capture) -> Result<String> {
    let log = root.join("requests.jsonl");
    prepare(root, capture.fixture, capture.provider, capture.bin)?;
    let mut command = transport::quickshell(root);
    command
        .args(["-p", root.to_str().ok_or("non-UTF8 fixture directory")?])
        .env(
            "PATH",
            format!("{}:{}", root.join("bin").display(), env::var("PATH")?),
        )
        .env(capture.log_key, &log)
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
    let output = wait(child)?;
    let failure = format!("{}_FAIL", capture.marker);
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.status.success()
            && combined.contains(&format!("{}_PASS", capture.marker))
            && ![
                &failure,
                "ReferenceError:",
                "TypeError:",
                "Binding loop",
                "Failed to load configuration",
                "Cannot assign",
                "Unable to assign"
            ]
            .iter()
            .any(|marker| combined.contains(marker)),
        "{}\n{combined}",
        output.status
    );
    Ok(fs::read_to_string(log)?)
}
fn wait(mut child: std::process::Child) -> Result<std::process::Output> {
    group::finish(&mut child, 1000)?;
    Ok(child.wait_with_output()?)
}
