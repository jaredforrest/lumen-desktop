use super::*;

pub(super) fn pin(options: &Options) -> Result<Options> {
    let mut pinned = options.clone();
    pinned.sway = immutable_file(&options.sway)?;
    pinned.pointer = immutable_file(&options.pointer)?;
    pinned.keyboard = immutable_file(&if options.keyboard == Path::new("wtype") {
        program(
            "wtype",
            &BTreeMap::from([("PATH".into(), env!("LUMEN_EDGE_HELPER_PATH").into())]),
        )?
    } else {
        options.keyboard.clone()
    })?;
    pinned.lock = immutable_file(&options.lock)?;
    pinned.quickshell = options
        .quickshell
        .as_deref()
        .map(immutable_file)
        .transpose()?;
    pinned.constraint = options
        .constraint
        .as_deref()
        .map(immutable_file)
        .transpose()?;
    pinned.fontconfig = immutable_file(&options.fontconfig)?;
    pinned.software_driver = options
        .software_driver
        .as_deref()
        .map(fs::canonicalize)
        .transpose()?;
    if options.effects {
        let driver = pinned
            .software_driver
            .as_ref()
            .ok_or("Effects require --software-driver")?;
        require(
            driver.starts_with("/nix/store") && driver.join("lib/dri").is_dir(),
            "Immutable software driver required",
        )?;
        immutable_file(&driver.join("share/glvnd/egl_vendor.d/50_mesa.json"))?;
    }
    Ok(pinned)
}

pub(super) fn required(pinned: &Options) -> Result<(PathBuf, Vec<PathBuf>)> {
    let binary = immutable_file(&env::current_exe()?)?;
    let mut dependencies = vec![
        binary.clone(),
        pinned.sway.clone(),
        pinned.pointer.clone(),
        pinned.keyboard.clone(),
        pinned.lock.clone(),
        pinned.fontconfig.clone(),
        PathBuf::from(env!("LUMEN_EDGE_ISOLATION")),
    ];
    dependencies.extend(
        pinned
            .quickshell
            .iter()
            .chain(pinned.constraint.iter())
            .cloned(),
    );
    for name in [
        "timeout",
        "dbus-run-session",
        "dbus-daemon",
        "foot",
        "grim",
        "sleep",
        "git",
    ] {
        dependencies.push(immutable_file(&program(
            name,
            &BTreeMap::from([("PATH".into(), env!("LUMEN_EDGE_HELPER_PATH").into())]),
        )?)?);
    }
    dependencies.push(immutable_file(
        &pinned
            .sway
            .parent()
            .ok_or("Compositor directory")?
            .join("swaymsg"),
    )?);
    Ok((binary, dependencies))
}

fn extras(pinned: &Options, command: &mut Command) {
    if let Some(path) = &pinned.quickshell {
        command.arg("--quickshell").arg(path);
    }
    if let Some(path) = &pinned.constraint {
        command.arg("--constraint-client").arg(path);
    }
    if let Some(path) = &pinned.software_driver {
        command.arg("--software-driver").arg(path);
    }
    if pinned.effects {
        command.arg("--effects");
    }
    if pinned.constraints_only {
        command.arg("--constraints-only");
    }
}

pub(super) fn isolate(
    output: &std::path::Path,
    source: &std::path::Path,
    pinned: &Options,
    binary: &std::path::Path,
) -> Result<Command> {
    let mut parent_namespaces = namespaces()?;
    parent_namespaces["devptsDevice"] = json!(fs::metadata("/dev/pts")?.dev());
    let mut command = Command::new(env!("LUMEN_EDGE_ISOLATION"));
    command
        .arg("run")
        .arg("--source")
        .arg(source)
        .arg("--output")
        .arg(output)
        .arg("--private-pty");
    if pinned.effects {
        command.arg("--software-graphics");
    }
    command
        .arg("--")
        .arg(binary)
        .args(["--inside", "--output", "/artifacts"]);
    command
        .arg("--sway")
        .arg(&pinned.sway)
        .arg("--pointer")
        .arg(&pinned.pointer)
        .arg("--keyboard")
        .arg(&pinned.keyboard)
        .arg("--lock")
        .arg(&pinned.lock);
    command
        .arg("--font-config")
        .arg(&pinned.fontconfig)
        .arg("--parent-namespaces")
        .arg(serde_json::to_string(&parent_namespaces)?);
    extras(pinned, &mut command);
    command.env("PATH", env!("LUMEN_EDGE_HELPER_PATH"));
    // Drop any inherited controlling terminal before entering the new PTY mount.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    Ok(command)
}

pub(super) fn outer(options: &Options) -> Result<()> {
    require(!options.output.exists(), "Fresh output directory required")?;
    fs::create_dir_all(&options.output)?;
    fs::set_permissions(&options.output, fs::Permissions::from_mode(0o700))?;
    let output = fs::canonicalize(&options.output)?;
    let source = fs::canonicalize(env::current_dir()?)?;
    let pinned = pin(options)?;
    let (binary, dependencies) = required(&pinned)?;
    let frozen = FrozenSource::new(
        &source,
        &source.join("tests/desktop/edge-layouts-rust/src/main.rs"),
        &dependencies,
    )
    .map_err(|error| fail(error.to_string()))?;
    let mut command = isolate(&output, &source, &pinned, &binary)?;
    let status = command.status();
    generated(&output, &output).map_err(|error| fail(error.to_string()))?;
    frozen
        .finish(
            &output,
            status
                .as_ref()
                .ok()
                .and_then(|value| value.code())
                .unwrap_or(1),
        )
        .map_err(|error| fail(error.to_string()))?;
    fs::write(
        output.join("required-tools.json"),
        serde_json::to_vec_pretty(
            &json!({"tools":dependencies,"fontconfig":pinned.fontconfig,"softwareDriver":pinned.software_driver}),
        )?,
    )?;
    require(status?.success(), "Isolated edge-layout acceptance failed")
}
