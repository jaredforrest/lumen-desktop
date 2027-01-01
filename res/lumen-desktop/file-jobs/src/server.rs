use super::{
    Arc, AtomicBool, Duration, Instant, JobResult, Jobs, Mutex, Ordering, Trash, UnixListener,
    Value, Write, default_journal, endpoint, fs, json, read_line, thread,
};
static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn signal_stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

fn controller(slot: &Mutex<Option<Arc<Trash>>>) -> JobResult<Arc<Trash>> {
    let mut current = slot.lock().map_err(|_| "Trash controller interrupted")?;
    if let Some(trash) = current.as_ref() {
        return Ok(Arc::clone(trash));
    }
    let trash = Arc::new(Trash::new()?);
    *current = Some(Arc::clone(&trash));
    Ok(trash)
}

fn validate_trash_request(action: &str, input: &Value) -> JobResult<()> {
    let fields: &[&str] = match action {
        "trash-prepare" => &["mode", "items"],
        "trash-confirm" | "trash-cancel" => &["token"],
        "trash-stop" | "trash-status" => &[],
        "trash-inspect" => &["operationId"],
        "trash-capabilities" => &["location"],
        _ => return Err("Unsupported Trash request".into()),
    };
    let object = input.as_object().ok_or("Unsupported Trash request")?;
    if object
        .keys()
        .any(|key| key != "action" && !fields.contains(&key.as_str()))
    {
        return Err("Unsupported Trash request".into());
    }
    Ok(())
}
fn trash_request(
    jobs: &Jobs,
    trash: &Mutex<Option<Arc<Trash>>>,
    input: &Value,
    action: &str,
) -> JobResult<Value> {
    validate_trash_request(action, input)?;
    if action == "trash-capabilities" {
        let available = input["location"] == "trash:";
        return Ok(json!({"available":available,"fallback":false,
                "scope":"Only recognized items already in personal Trash",
                "reason":if available {""} else {"Permanent deletion is unavailable for this location"}}));
    }
    let trash = controller(trash)?;
    return match action {
        "trash-status" => trash.status(),
        "trash-inspect" => trash.inspect(&input["operationId"]),
        "trash-prepare" => trash.prepare(
            &input["mode"],
            input.get("items").filter(|value| !value.is_null()),
        ),
        "trash-cancel" => trash.cancel(&input["token"]),
        "trash-stop" => trash.stop(),
        "trash-confirm" => {
            let busy = jobs.state()["jobs"].as_array().is_some_and(|items| {
                items.iter().any(|job| {
                    ["running", "cancelling"].contains(&job["state"].as_str().unwrap_or(""))
                })
            });
            trash.confirm(&input["token"], busy)
        }
        _ => unreachable!(),
    };
}
fn request(jobs: &Arc<Jobs>, trash: &Mutex<Option<Arc<Trash>>>, input: &Value) -> JobResult<Value> {
    let action = input["action"].as_str().unwrap_or("");
    if action.starts_with("trash-") {
        return trash_request(jobs, trash, input, action);
    }
    match input["action"].as_str() {
        Some("job-start") => {
            if trash
                .lock()
                .map_err(|_| "Trash controller interrupted")?
                .as_ref()
                .is_some_and(|trash| trash.busy())
            {
                return Err("Wait for the current Trash deletion or stop it first".into());
            }
            jobs.start(input.clone())
        }
        Some("job-cancel") => Ok(jobs.cancel(input["job"].as_str().ok_or("Missing job ID")?)),
        Some("job-status") => Ok(jobs.state()),
        _ => Err("Unknown file job request".into()),
    }
}

fn listen(path: &std::path::Path) -> JobResult<UnixListener> {
    if path.exists() {
        fs::remove_file(&path).map_err(|error| error.to_string())?;
    }
    let listener = UnixListener::bind(&path).map_err(|error| error.to_string())?;
    listener
        .set_nonblocking(true)
        .map_err(|error| error.to_string())?;
    Ok(listener)
}
pub(super) fn serve() -> JobResult<()> {
    // SAFETY: Set scalar permission bits at startup before accepting jobs.
    unsafe {
        libc::umask(0o077);
        libc::signal(
            libc::SIGTERM,
            signal_stop as *const () as libc::sighandler_t,
        );
        libc::signal(libc::SIGINT, signal_stop as *const () as libc::sighandler_t);
    }
    let jobs = Arc::new(Jobs::new(Some(default_journal()?)));
    let trash = Mutex::new(None);
    let path = endpoint()?;
    let listener = listen(&path)?;
    while !STOP.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((mut conn, _)) => {
                conn.set_read_timeout(Some(Duration::from_secs(3)))
                    .map_err(|error| error.to_string())?;
                let result = read_line(&mut conn, 1024 * 1024)
                    .and_then(|line| {
                        serde_json::from_slice::<Value>(&line).map_err(|error| error.to_string())
                    })
                    .and_then(|input| request(&jobs, &trash, &input));
                let reply = match result {
                    Ok(value) => value,
                    Err(error) => json!({"error":error}),
                };
                let _ = writeln!(conn, "{reply}");
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    jobs.cancel_all();
    if let Some(trash) = trash
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    {
        let _ = trash.stop();
        trash.close();
    }
    let until = Instant::now() + Duration::from_secs(115);
    while Instant::now() < until
        && jobs.state()["jobs"].as_array().is_some_and(|items| {
            items
                .iter()
                .any(|job| ["running", "cancelling"].contains(&job["state"].as_str().unwrap_or("")))
        })
    {
        thread::sleep(Duration::from_millis(50));
    }
    drop(listener);
    let _ = fs::remove_file(path);
    Ok(())
}
