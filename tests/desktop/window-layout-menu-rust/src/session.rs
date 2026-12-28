use super::*;

pub(super) fn start_bus(
    executable: &Path,
    config: &Path,
    output: &Path,
    values: &BTreeMap<String, String>,
) -> Result<(Managed, String)> {
    let log_path = output.join("bus.log");
    let mut bus = Managed(
        Command::new(executable)
            .arg("--nofork")
            .arg("--print-address=1")
            .arg(format!("--config-file={}", config.display()))
            .env_clear()
            .envs(values)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(File::create(&log_path)?))
            .spawn()?,
    );
    let stdout = bus
        .0
        .stdout
        .take()
        .ok_or("Private bus address pipe missing")?;
    let (sender, receiver) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut address = String::new();
        let result = BufReader::new(stdout)
            .take(4097)
            .read_line(&mut address)
            .map(|_| address);
        let _ = sender.send(result);
    });
    let received = receiver.recv_timeout(Duration::from_secs(5));
    let address = received.as_ref().ok().and_then(|r| r.as_ref().ok());
    let valid =
        address.is_some_and(|s| s.starts_with("unix:") && s.ends_with('\n') && s.len() <= 4096);
    if !valid {
        let observed = bus.0.try_wait()?;
        if observed.is_none() {
            let _ = bus.0.kill();
        }
        let final_status = bus.0.wait()?;
        let _ = reader.join();
        let mut stderr = String::new();
        File::open(&log_path)?
            .take(8192)
            .read_to_string(&mut stderr)?;
        let diagnostic = format!(
            "Private bus startup failed: observed={observed:?}; final={final_status}; address={received:?}; stderr={stderr}"
        );
        fs::write(output.join("bus-startup-failure.txt"), &diagnostic)?;
        return Err(fail(diagnostic));
    }
    let address = received??;
    reader
        .join()
        .map_err(|_| "Private bus address reader panicked")?;
    Ok((bus, address.trim().into()))
}

pub(super) fn wait_display(runtime: &Path, sway: &mut Managed, log: &Path) -> Result<String> {
    let until = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(path) = fs::read_dir(runtime)?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .find(|path| {
                path.file_name().is_some_and(|name| {
                    let name = name.to_string_lossy();
                    name.starts_with("wayland-") && !name.ends_with(".lock")
                })
            })
        {
            return Ok(path
                .file_name()
                .ok_or("Wayland name missing")?
                .to_string_lossy()
                .into_owned());
        }
        if let Some(status) = sway.0.try_wait()? {
            return Err(fail(format!(
                "Headless compositor exited {status}: {}",
                fs::read_to_string(log).unwrap_or_default()
            )));
        }
        if Instant::now() >= until {
            return Err(fail(format!(
                "Headless compositor did not expose display: {}",
                fs::read_to_string(log).unwrap_or_default()
            )));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
