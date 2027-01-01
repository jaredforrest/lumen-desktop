use super::{
    Arc, AsRawFd, AtomicBool, Command, CommandExt, Duration, Instant, Ordering, Path, Read,
    Unavailable, Value, Write, json, thread, unavailable,
};
use std::process::{Child, ChildStdout, ExitStatus};
pub(super) fn run_content(
    resource: &Path,
    operation: &str,
    parameters: &Value,
    cancel: &AtomicBool,
) -> Result<Value, Unavailable> {
    let (mut child, writer) = start(resource, operation, parameters)?;
    let output = nonblocking_output(&mut child)?;
    let reader_stop = Arc::new(AtomicBool::new(false));
    let reader_done = reader_stop.clone();
    let reader = thread::spawn(move || read_output(output, reader_done));
    let deadline = Instant::now() + Duration::from_secs(75);
    let status = loop {
        if cancel.load(Ordering::SeqCst) {
            // SAFETY: The unreaped group leader pins the process group until wait.
            unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) };
            let _ = child.wait();
            reader_stop.store(true, Ordering::SeqCst);
            let _ = writer.join();
            let _ = reader.join();
            return Err(unavailable("canceled", "Content action canceled"));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                // SAFETY: The unreaped group leader pins the process group until wait.
                unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) };
                let _ = child.wait();
                reader_stop.store(true, Ordering::SeqCst);
                let _ = writer.join();
                let _ = reader.join();
                return Err(unavailable(
                    "provider_timeout",
                    "The content action timed out",
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(_) => {
                return Err(unavailable(
                    "provider_failure",
                    "The content provider failed",
                ));
            }
        }
    };
    reader_stop.store(true, Ordering::SeqCst);
    let _ = writer.join();
    let bytes = reader
        .join()
        .map_err(|_| unavailable("provider_failure", "The content provider failed"))?
        .map_err(|_| unavailable("provider_failure", "The content provider failed"))?;
    decode(status, bytes)
}
fn decode(status: ExitStatus, bytes: Vec<u8>) -> Result<Value, Unavailable> {
    if !status.success() || bytes.len() > 8 * 1024 * 1024 {
        return Err(unavailable(
            "provider_failure",
            "The content provider failed",
        ));
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| {
        unavailable(
            "provider_failure",
            "The content provider returned an invalid result",
        )
    })?;
    if !value.is_object() {
        return Err(unavailable(
            "provider_failure",
            "The content provider returned an invalid result",
        ));
    }
    Ok(value)
}
fn nonblocking_output(child: &mut Child) -> Result<ChildStdout, Unavailable> {
    let output = child
        .stdout
        .take()
        .ok_or_else(|| unavailable("provider_failure", "The content provider is unavailable"))?;
    // A helper may leave descendants with its stdout pipe open. Read without a
    // blocking join so an exited leader cannot strand the preview worker.
    // SAFETY: The output pipe remains owned and F_GETFL requires no third argument.
    let flags = unsafe { libc::fcntl(output.as_raw_fd(), libc::F_GETFL) };
    if flags < 0
        // SAFETY: F_SETFL takes integer flags on the same live pipe.
        || unsafe { libc::fcntl(output.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(unavailable(
            "provider_failure",
            "The content provider failed",
        ));
    }
    Ok(output)
}
fn read_output(mut output: ChildStdout, reader_done: Arc<AtomicBool>) -> Result<Vec<u8>, ()> {
    let mut bytes = Vec::new();
    let mut block = [0_u8; 8192];
    loop {
        match output.read(&mut block) {
            Ok(0) => break,
            Ok(count) => {
                bytes.extend_from_slice(&block[..count]);
                if bytes.len() > 8 * 1024 * 1024 {
                    return Err(());
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if reader_done.load(Ordering::SeqCst) {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => return Err(()),
        }
    }
    Ok(bytes)
}
fn start(
    resource: &Path,
    operation: &str,
    parameters: &Value,
) -> Result<(Child, thread::JoinHandle<std::io::Result<()>>), Unavailable> {
    let mut request = json!({"action":operation,"path":resource});
    if operation == "ocr" {
        request["page"] = parameters.get("page").cloned().unwrap_or(json!(1));
        if let Some(seconds) = parameters.get("seconds") {
            request["seconds"] = seconds.clone();
        }
    }
    let helper =
        std::env::var("LUMEN_CONTEXT_TOOLS").unwrap_or_else(|_| "lumen-context-tools".into());
    let mut child = Command::new(helper)
        .process_group(0)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|_| unavailable("provider_failure", "The content provider is unavailable"))?;
    let input = child
        .stdin
        .take()
        .ok_or_else(|| unavailable("provider_failure", "The content provider is unavailable"))?;
    let payload = format!("{request}\n");
    let writer = thread::spawn(move || {
        let mut input = input;
        input.write_all(payload.as_bytes())
    });
    Ok((child, writer))
}
