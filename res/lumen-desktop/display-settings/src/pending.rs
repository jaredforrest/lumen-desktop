use super::{
    AsRawFd, BufRead, BufReader, Command, DisplayResult, Duration, File, OpenOptions,
    OpenOptionsExt, Path, PathBuf, Stdio, SystemTime, UNIX_EPOCH, Value, Write, apply_one, env, fs,
    identity, json, mpsc, output_data, thread,
};
pub(super) fn pending_path() -> DisplayResult<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is missing")?)
            .join("lumen-display-change.json"),
    )
}

pub(super) fn lock(path: &Path) -> DisplayResult<File> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path.with_extension("lock"))
        .map_err(|error| error.to_string())?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(file)
}

pub(super) fn atomic(path: &Path, data: &Value) -> DisplayResult<()> {
    fs::create_dir_all(path.parent().ok_or("Pending path has no parent")?)
        .map_err(|error| error.to_string())?;
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|error| error.to_string())?;
        serde_json::to_writer(&mut file, data).map_err(|error| error.to_string())?;
        file.flush().map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        fs::rename(&temp, path).map_err(|error| error.to_string())
    })();
    if temp.exists() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub(super) fn read(path: &Path) -> Value {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

pub(super) fn now() -> DisplayResult<f64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs_f64())
}

pub(super) fn confirmation_live(state: &Value, token: Option<&str>, time: f64) -> bool {
    state["token"]
        .as_str()
        .is_some_and(|expected| Some(expected) == token)
        && time < state["deadline"].as_f64().unwrap_or(0.0)
}

pub(super) fn revert(pending: &Path, token: Option<&str>) -> DisplayResult<()> {
    let state = read(pending);
    if state.as_object().is_none_or(|object| object.is_empty())
        || token.is_some_and(|token| state["token"] != token)
    {
        return Ok(());
    }
    let outputs = output_data()?;
    let mut errors = Vec::new();
    for previous in state["previous"]
        .as_array()
        .ok_or("Missing previous layouts")?
    {
        if outputs
            .iter()
            .any(|screen| screen["active"] == true && identity(screen) == previous["identity"])
        {
            if let Err(error) = apply_one(previous) {
                errors.push(error);
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    if pending.exists() {
        fs::remove_file(pending).map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub(super) fn start_guard(token: &str) -> DisplayResult<()> {
    let executable = env::current_exe().map_err(|error| error.to_string())?;
    let mut child = Command::new("lumen-launch-app")
        .arg("--")
        .arg(executable)
        .arg("guard")
        .arg(token)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    let stdout = child.stdout.take().ok_or("No guard output")?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let result = BufReader::new(stdout).read_line(&mut line);
        let _ = sender.send((result, line));
    });
    match receiver.recv_timeout(Duration::from_secs(5)) {
        Ok((Ok(_), line)) if line.trim() == "ready" => Ok(()),
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            Err("Could not start display rollback protection; no settings changed".into())
        }
    }
}
