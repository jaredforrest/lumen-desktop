use super::*;
static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn stop(_signal: i32) {
    STOP.store(true, Ordering::SeqCst);
}
pub(super) fn gate() -> Result<()> {
    let provider = PathBuf::from(env::args_os().nth(1).ok_or("Provider path required")?);
    let out = output()?;
    let mut child = Command::new(provider)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let pid = child.id();
    append(
        &out.join("providers.jsonl"),
        &json!({"pid":pid,"start":stat_start(pid)?}),
    )?;
    fs::write(out.join("provider.pid"), pid.to_string())?;
    fs::write(out.join("transport.pid"), std::process::id().to_string())?;
    // SAFETY: stop is a static C handler that performs only an atomic store.
    unsafe {
        libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t);
    }
    let requests: Arc<Mutex<HashMap<i64, Value>>> = Arc::new(Mutex::new(HashMap::new()));
    let lock = Arc::new(Mutex::new(()));
    let input = child.stdin.take().ok_or("Provider stdin")?;
    let stdout = child.stdout.take().ok_or("Provider stdout")?;

    forward(input, &requests, &lock, &out);
    let pid = Arc::new(Process::pin(pid)?);
    monitor(&out, pid.clone());
    responses(stdout, requests, lock, &out, pid)?;
    let _ = child.kill();
    let _ = child.wait();
    Ok(())
}

type Requests = Arc<Mutex<HashMap<i64, Value>>>;
fn forward(
    input: std::process::ChildStdin,
    requests: &Requests,
    lock: &Arc<Mutex<()>>,
    out: &PathBuf,
) {
    let request_map = requests.clone();
    let log_lock = lock.clone();
    let request_out = out.clone();
    thread::spawn(move || {
        let mut provider_input = input;
        for line in io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let Ok(data) = serde_json::from_str::<Value>(&line) else {
                break;
            };
            if let Some(id) = data["id"].as_i64() {
                request_map.lock().unwrap().insert(id, data.clone());
            }
            let _guard = log_lock.lock().unwrap();
            let _ = append(
                &request_out.join("transport.jsonl"),
                &json!({"kind":"request","data":data}),
            );
            if writeln!(provider_input, "{line}").is_err() {
                break;
            }
            let _ = provider_input.flush();
        }
    });
}
fn monitor(out: &PathBuf, pid: Arc<Process>) {
    let monitor_out = out.clone();
    thread::spawn(move || {
        loop {
            if STOP.load(Ordering::SeqCst) && !monitor_out.join("defer-stop").exists() {
                let _ = pid.send(libc::SIGTERM);
                std::process::exit(0)
            }
            pause(20)
        }
    });
}
fn responses(
    stdout: std::process::ChildStdout,
    requests: Requests,
    lock: Arc<Mutex<()>>,
    out: &PathBuf,
    pid: Arc<Process>,
) -> Result<()> {
    for line in BufReader::new(stdout).lines() {
        let line = line?;
        let data: Value = serde_json::from_str(&line)?;
        let req = requests
            .lock()
            .unwrap()
            .get(&data["id"].as_i64().unwrap_or(-1))
            .cloned()
            .unwrap_or(Value::Null);
        let hold = hold_path(out, &req);
        {
            let _guard = lock.lock().unwrap();
            append(
                &out.join("transport.jsonl"),
                &json!({"kind":"response","data":data}),
            )?;
        }
        if hold.exists() {
            let delayed_out = out.clone();
            let delayed_lock = lock.clone();
            let pid = pid.clone();
            thread::spawn(move || {
                while hold.exists() {
                    pause(20)
                }
                let _guard = delayed_lock.lock().unwrap();
                println!("{data}");
                let _ = io::stdout().flush();
                let _ = append(
                    &delayed_out.join("transport.jsonl"),
                    &json!({"kind":"released","data":data}),
                );
                if STOP.load(Ordering::SeqCst) {
                    let _ = pid.send(libc::SIGTERM);
                    std::process::exit(0)
                }
            });
        } else {
            let _guard = lock.lock().unwrap();
            println!("{data}");
            io::stdout().flush()?;
        }
    }
    Ok(())
}

fn hold_path(out: &Path, req: &Value) -> PathBuf {
    let action = req["action"].as_str().unwrap_or("");
    let query = req["query"]
        .as_str()
        .or_else(|| {
            req["path"]
                .as_str()
                .and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
        })
        .unwrap_or("");
    out.join(format!("hold-{action}-{query}"))
}
