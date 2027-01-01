use super::*;
pub(super) fn wait_for_socket(socket: &Path, child: &mut Child) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !socket.exists() {
        if let Some(status) = child.try_wait()? {
            return Err(fail(format!(
                "Speech Dispatcher exited before socket readiness: {status}"
            )));
        }
        if Instant::now() >= deadline {
            return Err(fail("Speech Dispatcher socket timed out"));
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

pub(super) fn main_inner() -> Result<()> {
    if utility_command()? {
        return Ok(());
    }
    let (dispatcher, output) = prepare()?;
    let private = tempfile::tempdir()?;
    let (socket, protocol, command, _runtime) = configure(&output, &dispatcher)?;
    let mut child = launch(&private, &socket, &output, &command)?;
    let started = Instant::now();
    let result = (|| {
        wait_for_socket(&socket, &mut child)?;
        run_transport(&socket, &protocol, &output, private.path())
    })();
    let before_cleanup = shutdown(&mut child)?;
    fs::write(
        output.join("dispatcher-process.json"),
        serde_json::to_vec_pretty(&json!({
            "command": command, "socket": socket, "socketPathBytes": socket.as_os_str().len(),
            "elapsedSeconds": started.elapsed().as_secs_f64(), "pid": child.id(),
            "statusBeforeCleanup": before_cleanup.map(|status| status.to_string()),
            "statusAfterCleanup": child.try_wait()?.map(|status| status.to_string()),
            "result": result.as_ref().err().map(|error| error.to_string()),
            "stdoutAndStderr": output.join("dispatcher.log"), "providerLogs": output.join("speech-logs")
        }))?,
    )?;
    retire(&output)?;
    result
}

fn prepare() -> Result<(PathBuf, PathBuf)> {
    let (dispatcher, source, output) = arguments()?;
    let dispatcher = fs::canonicalize(dispatcher)?;
    let source = fs::canonicalize(source)?;
    if !dispatcher.starts_with("/nix/store") || !source.starts_with("/nix/store") {
        return Err(fail("Pinned immutable speech inputs required"));
    }
    fs::create_dir(&output)?;
    let output = fs::canonicalize(output)?;
    fs::write(
        output.join("source-proof.json"),
        serde_json::to_string_pretty(&source_proof(&source)?)?,
    )?;
    Ok((dispatcher, output))
}
fn launch(
    private: &tempfile::TempDir,
    socket: &Path,
    output: &Path,
    command: &[String],
) -> Result<OwnedChild> {
    let mut environment = env::vars_os().collect::<std::collections::BTreeMap<_, _>>();
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        environment.remove(&std::ffi::OsString::from(key));
    }
    for (key, value) in [
        ("HOME", private.path().display().to_string()),
        ("XDG_RUNTIME_DIR", private.path().display().to_string()),
        (
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}/no-session", private.path().display()),
        ),
        (
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/no-system", private.path().display()),
        ),
        (
            "PULSE_SERVER",
            format!("unix:{}/no-audio", private.path().display()),
        ),
        (
            "ALSA_CONFIG_PATH",
            private.path().join("no-alsa").display().to_string(),
        ),
        (
            "SPEECHD_ADDRESS",
            format!("unix_socket:{}", socket.display()),
        ),
        (
            "PATH",
            output.join("speech-empty-bin").display().to_string(),
        ),
    ] {
        environment.insert(key.into(), value.into());
    }
    let log = File::create(output.join("dispatcher.log"))?;
    let child = OwnedChild(
        Command::new(&command[0])
            .args(&command[1..])
            .env_clear()
            .envs(environment)
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .spawn()?,
    );
    Ok(child)
}
fn shutdown(child: &mut Child) -> Result<Option<std::process::ExitStatus>> {
    let before_cleanup = child.try_wait()?;
    if child.try_wait()?.is_none() {
        // SAFETY: try_wait confirms the owned child PID is still reserved for this leader.
        if unsafe { libc::kill(child.id() as i32, libc::SIGTERM) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if child.try_wait()?.is_some() {
                break;
            }
            if Instant::now() >= deadline {
                child.kill()?;
                child.wait()?;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
    Ok(before_cleanup)
}
