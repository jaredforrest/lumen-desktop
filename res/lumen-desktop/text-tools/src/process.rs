use super::{
    Command, Duration, Instant, Ordering, Read, Result, STOP, Stdio, Value, Write, thread,
};
pub(super) fn command(
    name: &str,
    args: &[&str],
    input: Option<&[u8]>,
    timeout: Duration,
) -> Result<Vec<u8>> {
    let mut child = Command::new(name)
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("Missing command stdout")?;
    let stderr = child.stderr.take().ok_or("Missing command stderr")?;
    let out_reader = reader(stdout);
    let err_reader = reader(stderr);
    let result = run_command(name, &mut child, input, timeout);
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let stdout = out_reader.join();
    let stderr = err_reader.join();
    let status = result?;
    let stdout = stdout
        .map_err(|_| "Command reader failed")?
        .map_err(|e| e.to_string())?;
    let stderr = stderr
        .map_err(|_| "Command reader failed")?
        .map_err(|e| e.to_string())?;
    response(name, status.success(), stdout, stderr)
}
fn run_command(
    name: &str,
    child: &mut std::process::Child,
    input: Option<&[u8]>,
    timeout: Duration,
) -> Result<std::process::ExitStatus> {
    if let Some(bytes) = input {
        child
            .stdin
            .take()
            .ok_or("Missing command stdin")?
            .write_all(bytes)
            .map_err(|e| e.to_string())?;
    }
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if STOP.load(Ordering::SeqCst) {
            return Err("Speech stopped".into());
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok(status);
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err(format!("{name} timed out"))
}
pub(super) fn output(name: &str, args: &[&str], timeout: u64) -> Result<String> {
    String::from_utf8(command(name, args, None, Duration::from_secs(timeout))?)
        .map_err(|e| e.to_string())
}
fn response(name: &str, success: bool, stdout: Vec<u8>, stderr: Vec<u8>) -> Result<Vec<u8>> {
    if success {
        return Ok(stdout);
    }
    if let Ok(reply) = serde_json::from_slice::<Value>(&stdout) {
        if let Some(error) = reply["error"].as_str() {
            return Err(error.to_owned());
        }
    }
    let error = String::from_utf8_lossy(&stderr).trim().to_owned();
    return Err(if error.is_empty() {
        format!("{name} failed")
    } else {
        error
    });
}

fn reader(mut stream: impl Read + Send + 'static) -> thread::JoinHandle<std::io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut data = Vec::new();
        stream.read_to_end(&mut data).map(|_| data)
    })
}
