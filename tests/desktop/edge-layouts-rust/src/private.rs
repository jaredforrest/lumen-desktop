use super::*;

pub(super) fn check_identity() -> Result<()> {
    require(
        std::process::id() == 1
            // SAFETY: This credential query takes no arguments and returns the user ID by value.
            && unsafe { libc::getuid() } != 0
            && env::current_dir()? == Path::new("/source")
            && env::var("HOME")? == "/home/fixture"
            && fs::read_to_string("/proc/sys/kernel/hostname")?.trim() == "fixture",
        "Private namespace boundary required",
    )?;
    Ok(())
}

pub(super) fn check_namespaces(options: &Options) -> Result<(Value, &Value)> {
    let actual = namespaces()?;
    let parent = options
        .parent_namespaces
        .as_ref()
        .ok_or("Parent namespace identities required")?;
    for name in ["user", "pid", "mnt", "net", "ipc", "uts"] {
        require(
            parent[name].is_string() && actual[name] != parent[name],
            format!("Namespace {name} was not isolated"),
        )?;
    }
    require(
        !Path::new("/.old-root").exists()
            && !["dri", "snd", "video0"]
                .iter()
                .any(|name| Path::new("/dev").join(name).exists())
            && Path::new("/dev/udmabuf").exists() == options.effects,
        "Unexpected host root or hardware device",
    )?;
    Ok((actual, parent))
}

pub(super) fn check_terminal(options: &Options, actual: &Value, parent: &Value) -> Result<()> {
    require(
        Path::new("/dev/pts/ptmx").exists()
            && Some(fs::metadata("/dev/pts")?.dev()) != parent["devptsDevice"].as_u64()
            && OpenOptions::new()
                .read(true)
                .write(true)
                .open("/dev/tty")
                .is_err(),
        "Private PTY instance or controlling-terminal detachment missing",
    )?;
    fs::write(
        options.output.join("namespace-boundary.json"),
        serde_json::to_vec_pretty(
            &json!({"uid":unsafe{libc::getuid()},"pid":std::process::id(),"parent":parent,"current":actual,
                    "privatePty":true,"mounts":fs::read_to_string("/proc/self/mountinfo")?}),
        )?,
    )?;
    Ok(())
}

pub(super) fn runtime(options: &Options) -> Result<(PathBuf, tempfile::TempDir, PathBuf)> {
    let output = fs::canonicalize(&options.output)?;
    let private = tempfile::Builder::new().prefix("lumen-edge-").tempdir()?;
    fs::set_permissions(private.path(), fs::Permissions::from_mode(0o700))?;
    for key in ["config", "state", "data", "cache"] {
        fs::create_dir(private.path().join(key))?;
    }
    let config = private.path().join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            private.path().display()
        ),
    )?;
    Ok((output, private, config))
}

pub(super) fn settings(
    options: &Options,
    private: &tempfile::TempDir,
) -> Result<BTreeMap<String, String>> {
    let values = environment(private.path(), options.effects);
    let mut values = values;
    values.insert(
        "FONTCONFIG_FILE".into(),
        options.fontconfig.display().to_string(),
    );
    if options.effects {
        let driver = options
            .software_driver
            .as_ref()
            .ok_or("Software driver required")?;
        values.insert(
            "__EGL_VENDOR_LIBRARY_FILENAMES".into(),
            driver
                .join("share/glvnd/egl_vendor.d/50_mesa.json")
                .display()
                .to_string(),
        );
        values.insert(
            "LIBGL_DRIVERS_PATH".into(),
            driver.join("lib/dri").display().to_string(),
        );
        values.insert("GALLIUM_DRIVER".into(), "llvmpipe".into());
        values.remove("LIBGL_ALWAYS_SOFTWARE");
    }
    Ok(values)
}

pub(super) fn launch(
    options: &Options,
    output: &std::path::Path,
    private: &tempfile::TempDir,
    config: &std::path::Path,
    values: BTreeMap<String, String>,
) -> Result<Command> {
    let keyboard = if options.keyboard == Path::new("wtype") {
        program("wtype", &values)?
    } else {
        fs::canonicalize(&options.keyboard)?
    };
    let mut command = Command::new(program("timeout", &values)?);
    command
        .arg("130s")
        .arg(program("dbus-run-session", &values)?)
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?);
    command
        .arg("--sway")
        .arg(fs::canonicalize(&options.sway)?)
        .arg("--pointer")
        .arg(fs::canonicalize(&options.pointer)?)
        .arg("--keyboard")
        .arg(keyboard)
        .arg("--lock")
        .arg(fs::canonicalize(&options.lock)?);
    command
        .arg("--output")
        .arg(output)
        .arg("--private")
        .arg(private.path())
        .arg("--font-config")
        .arg(&options.fontconfig);
    command.env_clear().envs(values);
    Ok(command)
}

pub(super) fn private_session(options: &Options) -> Result<()> {
    check_identity()?;
    let (actual, parent) = check_namespaces(options)?;
    check_terminal(options, &actual, parent)?;
    let (output, private, config) = runtime(options)?;
    let values = settings(options, &private)?;
    let mut command = launch(options, &output, &private, &config, values)?;
    if let Some(path) = &options.quickshell {
        command.arg("--quickshell").arg(fs::canonicalize(path)?);
    }
    if let Some(path) = &options.constraint {
        command
            .arg("--constraint-client")
            .arg(fs::canonicalize(path)?);
    }
    if options.effects {
        command.arg("--effects");
    }
    if let Some(path) = &options.software_driver {
        command.arg("--software-driver").arg(path);
    }
    if options.constraints_only {
        command.arg("--constraints-only");
    }
    let status = command.status()?;
    require(
        status.success(),
        format!("Private edge-layouts fixture exited {status}"),
    )
}
