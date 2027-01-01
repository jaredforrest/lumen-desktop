use super::*;
fn which(command: &Path) -> Result<PathBuf> {
    if command.components().count() > 1 {
        return Ok(fs::canonicalize(command)?);
    }
    for directory in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        let path = directory.join(command);
        if path.is_file() {
            return Ok(fs::canonicalize(path)?);
        }
    }
    Err(format!("command not found: {}", command.display()).into())
}

pub(super) fn outside(args: &Args) -> Result<()> {
    let parent = args
        .output
        .parent()
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let output = parent.join(
        args.output
            .file_name()
            .ok_or("output needs a final component")?,
    );
    fs::create_dir(&output)?;
    let assets = fs::canonicalize(&args.assets)?;
    let launcher = which(&args.launcher)?;
    if matches!(args.mode, Mode::Toggle) {
        return toggle_namespace(args, &assets, &output, &launcher);
    }
    private_session(args, &assets, &output, &launcher)
}

fn sandbox(source: &Path, output: &Path, path: OsString) -> Command {
    let mut command = Command::new("bwrap");
    command
        .args(["--unshare-all", "--die-with-parent", "--clearenv"])
        .args(["--ro-bind", "/nix/store", "/nix/store"])
        .arg("--ro-bind")
        .arg(source)
        .arg("/source")
        .arg("--bind")
        .arg(&output)
        .arg("/artifacts");
    command
        .args([
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--tmpfs",
            "/tmp",
            "--tmpfs",
            "/run",
            "--dir",
            "/run/fixture",
            "--tmpfs",
            "/home",
            "--dir",
            "/home/fixture",
        ])
        .args(["--setenv", "PATH"])
        .arg(path)
        .args([
            "--setenv",
            "HOME",
            "/home/fixture",
            "--setenv",
            "XDG_RUNTIME_DIR",
            "/run/fixture",
            "--setenv",
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/run/fixture/inert-session",
            "--setenv",
            "DBUS_SYSTEM_BUS_ADDRESS",
            "unix:path=/run/fixture/inert-system",
        ])
        .args(["--chdir", "/source", "--"]);
    command
}
fn toggle_namespace(args: &Args, assets: &Path, output: &Path, launcher: &Path) -> Result<()> {
    let source = assets
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or("assets must be under repository res/lumen-desktop/shell")?;
    let font_config = fs::canonicalize(
        args.font_config
            .as_ref()
            .ok_or("toggle requires --font-config")?,
    )?;
    let executable = fs::canonicalize(env::current_exe()?)?;
    let path = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|entry| entry.starts_with("/nix/store/"))
        .collect::<Vec<_>>();
    let path = env::join_paths(path)?;
    let status = sandbox(source, output, path)
        .arg(executable)
        .args([
            "toggle",
            "--inside",
            "--assets",
            "/source/res/lumen-desktop/shell",
            "--output",
            "/artifacts",
        ])
        .arg("--launcher")
        .arg(launcher)
        .arg("--font-config")
        .arg(font_config)
        .status()?;
    return if status.success() {
        Ok(())
    } else {
        Err("private Calendar toggle fixture failed".into())
    };
}

fn private_session(args: &Args, assets: &Path, output: &Path, launcher: &Path) -> Result<()> {
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let runtime = env::temp_dir().join(format!("calendar-qa-{}-{nonce}", std::process::id()));
    fs::create_dir(&runtime)?;
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))?;
    let mut command = Command::new("dbus-run-session");
    command
        .arg("--")
        .arg(env::current_exe()?)
        .arg(match args.mode {
            Mode::Card => "card",
            Mode::Window => "window",
            Mode::Popover => "popover",
            Mode::Toggle => "toggle",
        });
    command
        .args(["--inside", "--assets"])
        .arg(assets)
        .arg("--output")
        .arg(&output)
        .arg("--launcher")
        .arg(launcher);
    command
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("XDG_CONFIG_HOME", output.join("config"))
        .env("XDG_STATE_HOME", output.join("state"))
        .env("XDG_CACHE_HOME", output.join("cache"))
        .env("XDG_DATA_HOME", output.join("data"));
    command
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("SWAYSOCK")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env_remove("AT_SPI_BUS_ADDRESS");
    command
        .env("QT_ACCESSIBILITY", "0")
        .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0")
        .env("NO_AT_BRIDGE", "1")
        .env("GTK_A11Y", "none")
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/no-system-bus", runtime.display()),
        );
    if let Some(font_config) = &args.font_config {
        command
            .arg("--font-config")
            .arg(fs::canonicalize(font_config)?);
    }
    let status = command.status();
    for _ in 0..10 {
        if fs::remove_dir_all(&runtime).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    if !status?.success() {
        return Err("private calendar session failed".into());
    }
    Ok(())
}
