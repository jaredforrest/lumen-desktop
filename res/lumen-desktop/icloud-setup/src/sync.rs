use super::{
    AsRawFd, Command, Duration, Instant, OpenOptions, OpenOptionsExt, Path, Read, Result, Stdio,
    Utc, Write, fs, json, private_write, status, thread, validate_local_discovery,
};
pub(super) fn sync_failure(diagnostic: &str) -> &'static str {
    let lower = diagnostic.to_ascii_lowercase();
    if lower.contains("401") || lower.contains("unauthorized") {
        "iCloud rejected the account or password (401 Unauthorized). Use a Lumen app-specific password, not your usual \
            Lumen Account password. Check the account email and update the saved app-specific password in \
            Account Setup."
    } else if lower.contains("403") || lower.contains("forbidden") {
        "iCloud refused access (403 Forbidden). Check account access and the app-specific password in Account Setup."
    } else if lower.contains("certificate") {
        "The secure connection to iCloud could not be verified. Check the system clock and network connection."
    } else if lower.contains("aborted") || lower.contains("eoferror") {
        "Calendar discovery was not completed. Open Account Setup and finish its local collection prompts."
    } else {
        "iCloud sync failed. Check your network and account setup, then retry."
    }
}

fn run_command(command: &mut Command, timeout: Duration, discovery: bool) -> Result<()> {
    command.stdout(Stdio::null()).stderr(Stdio::piped());
    if discovery {
        command.stdin(Stdio::piped());
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let stderr_reader = child.stderr.take().map(|mut stderr| {
        thread::spawn(move || {
            let mut diagnostic = String::new();
            let mut chunk = [0u8; 4096];
            while let Ok(bytes) = stderr.read(&mut chunk) {
                if bytes == 0 {
                    break;
                }
                if diagnostic.len() < 65536 {
                    diagnostic.push_str(&String::from_utf8_lossy(&chunk[..bytes]));
                }
            }
            diagnostic
        })
    });
    if discovery {
        if let Some(mut stdin) = child.stdin.take() {
            thread::spawn(move || {
                let _ = stdin.write_all("y\n".repeat(4096).as_bytes());
            });
        }
    }
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let diagnostic = stderr_reader
                    .and_then(|reader| reader.join().ok())
                    .unwrap_or_default();
                return if status.success() {
                    Ok(())
                } else {
                    Err(sync_failure(&diagnostic).into())
                };
            }
            Ok(None) if started.elapsed() < timeout => thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(
                    "iCloud did not respond in time. Check the connection and retry.".into(),
                );
            }
            Err(_) => return Err(sync_failure("").into()),
        }
    }
}

pub(super) enum SyncMode {
    Existing,
    Discover,
    QuietDiscovery,
}

pub(super) fn run_sync(settings: &Path, mode: SyncMode) -> Result<()> {
    let quiet = matches!(mode, SyncMode::QuietDiscovery);
    let config = settings.join("vdirsyncer.conf");
    if !config.is_file() {
        return Err("iCloud is not configured. Run lumen-icloud-setup setup in a terminal.".into());
    }
    fs::create_dir_all(settings).map_err(|e| e.to_string())?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .mode(0o600)
        .open(settings.join("sync.lock"))
        .map_err(|e| e.to_string())?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("An iCloud sync is already running".into());
    }
    let mut result = status(settings);
    let outcome = (|| -> Result<()> {
        if !matches!(mode, SyncMode::Existing) {
            validate_local_discovery(&config)?;
            if !quiet {
                println!(
                    "Preparing local calendar and contact folders. Nothing will be created in iCloud."
                );
            }
            let mut command = Command::new("vdirsyncer");
            command.args(["--config", &config.to_string_lossy(), "discover"]);
            run_command(&mut command, Duration::from_secs(120), true)?;
        }
        for (action, seconds) in [("sync", 75), ("metasync", 15)] {
            let mut command = Command::new("vdirsyncer");
            command.args(["--config", &config.to_string_lossy(), action]);
            run_command(&mut command, Duration::from_secs(seconds), false)?;
        }
        Ok(())
    })();
    match outcome {
        Ok(()) => {
            result["lastSuccess"] =
                json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false));
            result["error"] = json!("");
            private_write(&settings.join("status.json"), &result.to_string())?;
            if !quiet {
                println!("iCloud calendars and contacts downloaded. Remote data is read-only.");
            }
            Ok(())
        }
        Err(error) => {
            result["error"] = json!(error);
            private_write(&settings.join("status.json"), &result.to_string())?;
            Err(error)
        }
    }
}
