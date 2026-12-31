// Warm the QuickShell disk cache in a disposable compositor and D-Bus session.
use std::{
    env,
    ffi::OsStr,
    fs, io,
    os::unix::{ffi::OsStrExt, fs::FileTypeExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::Duration,
};

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn launch_logged(command: &mut Command, name: &str) -> io::Result<Running> {
    let log = fs::File::create(name)?;
    command
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()
        .map(Running)
}

fn socket(prefix: &str) -> io::Result<Option<PathBuf>> {
    for entry in fs::read_dir("runtime")? {
        let entry = entry?;
        if entry.file_type()?.is_socket()
            && entry.file_name().as_bytes().starts_with(prefix.as_bytes())
        {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}

fn start_compositor() -> io::Result<Running> {
    fs::write(
        "sway.conf",
        "output HEADLESS-1 resolution 1280x720\nseat seat0 fallback true\n",
    )?;
    let mut sway = Command::new("sway");
    sway.args(["--unsupported-gpu", "-c", "sway.conf"])
        .env("WLR_BACKENDS", "headless")
        .env("WLR_HEADLESS_OUTPUTS", "1")
        .env("WLR_LIBINPUT_NO_DEVICES", "1")
        .env("WLR_RENDERER", "pixman");
    launch_logged(&mut sway, "sway.log")
}

fn wait_for_sockets(compositor: &mut Running) -> io::Result<(PathBuf, PathBuf)> {
    for _ in 0..150 {
        if let (Some(display), Some(ipc)) = (socket("wayland-")?, socket("sway-ipc")?) {
            return Ok((display, ipc));
        }
        if compositor.0.try_wait()?.is_some() {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    Err(io::Error::other(fs::read_to_string("sway.log")?))
}

fn start_shell(display: &OsStr, ipc: &Path, cache: &Path) -> io::Result<Running> {
    let launch = Command::new("lumen-desktop-shell")
        .arg("--print-env0")
        .output()?;
    if !launch.status.success() {
        return Err(io::Error::other("launcher failed"));
    }
    let mut shell = Command::new(env!("QUICKSHELL"));
    shell.env_clear();
    for entry in launch
        .stdout
        .split(|&b| b == 0)
        .filter(|entry| !entry.is_empty())
    {
        let index = entry
            .iter()
            .position(|&b| b == b'=')
            .ok_or_else(|| io::Error::other("malformed launcher entry"))?;
        shell.env(
            OsStr::from_bytes(&entry[..index]),
            OsStr::from_bytes(&entry[index + 1..]),
        );
    }
    shell
        .args(["--no-duplicate", "--path", env!("SHELL_ASSETS")])
        .env("SWAYSOCK", ipc)
        .env("WAYLAND_DISPLAY", display)
        .env("QT_QUICK_BACKEND", "software")
        .env("QT_ACCESSIBILITY", "0")
        .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0")
        .env("NO_AT_BRIDGE", "1")
        .env("GTK_A11Y", "none");
    shell
        .env("PIPEWIRE_REMOTE", "no-pipewire")
        .env(
            "PULSE_SERVER",
            format!("unix:{}/no-audio", env::current_dir()?.display()),
        )
        .env("QML_DISK_CACHE_PATH", cache)
        .env("LUMEN_SEARCH_ROOTS", "[]")
        .env("GH_CONFIG_DIR", env::current_dir()?.join("no-github"));
    launch_logged(&mut shell, "shell.log")
}

fn ready(output: &[u8]) -> io::Result<bool> {
    fs::write("status.json", output)?;
    let status = Command::new("jq")
        .args([
            "-e",
            "(.screens | length > 0) and (.referenceDock | any(.assigned))",
            "status.json",
        ])
        .stdout(Stdio::null())
        .status()?;
    Ok(status.success())
}

fn check_count(cache: &Path) -> io::Result<()> {
    let count = fs::read_dir(cache)?
        .collect::<io::Result<Vec<_>>>()?
        .iter()
        .filter(|item| item.path().is_file())
        .count();
    if count > 50 {
        return Ok(());
    }
    Err(io::Error::other(format!("only {count} cache files")))
}

fn main() -> io::Result<()> {
    let cache = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or_else(|| io::Error::other("missing cache"))?,
    );
    let mut compositor = start_compositor()?;
    let (display, ipc) = wait_for_sockets(&mut compositor)?;
    let name = display
        .file_name()
        .ok_or_else(|| io::Error::other("missing display name"))?;
    let mut shell = start_shell(name, &ipc, &cache)?;
    for _ in 0..200 {
        let output = Command::new(env!("QUICKSHELL"))
            .args([
                "ipc",
                "--pid",
                &shell.0.id().to_string(),
                "call",
                "desktop",
                "status",
            ])
            .env("SWAYSOCK", &ipc)
            .env("WAYLAND_DISPLAY", name)
            .output()?;
        if output.status.success() && ready(&output.stdout)? {
            return check_count(&cache);
        }
        if shell.0.try_wait()?.is_some() {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    Err(io::Error::other(fs::read_to_string("shell.log")?))
}
