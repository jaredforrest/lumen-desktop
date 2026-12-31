use super::{
    Child, Command, Duration, PathBuf, Receiver, Write, lines, message, mpsc, progress, stop_group,
    streaming_child,
};
pub(super) fn send_command(paths: &[PathBuf], address: &str) -> Command {
    let mut command = Command::new("iphone-airdrop");
    if paths.len() == 1 {
        command.arg("send").arg(&paths[0]).arg(address);
    } else {
        command.arg("send-files").arg(address).args(paths);
    }
    command
}

pub(super) fn send(paths: &[PathBuf], address: &str) -> Result<i32, String> {
    let mut transfer = streaming_child(&mut send_command(paths, address))?;
    let mut progress = progress("Sending…")?;
    let output = lines(&mut transfer);
    let mut tail: Vec<String> = Vec::new();
    let cancelled = monitor(&mut progress, &mut transfer, output, &mut tail)?;
    let result = transfer.wait().map_err(|error| error.to_string())?;
    if let Some(mut input) = progress.stdin.take() {
        let _ = input.write_all(if !cancelled && result.success() {
            b"100\n"
        } else {
            b"# Stopped\n"
        });
    }
    if progress
        .try_wait()
        .map_err(|error| error.to_string())?
        .is_none()
    {
        let _ = progress.kill();
    }
    let _ = progress.wait();
    if cancelled {
        return Ok(130);
    }
    if !result.success() {
        let detail = tail
            .iter()
            .rev()
            .find(|line| line.to_ascii_lowercase().contains("declined"))
            .map(String::as_str)
            .unwrap_or("Transfer failed. Check AirDrop and try again.");
        message("error", detail);
    }
    Ok(result.code().unwrap_or(1))
}

fn monitor(
    progress: &mut Child,
    transfer: &mut Child,
    output: Receiver<String>,
    tail: &mut Vec<String>,
) -> Result<bool, String> {
    let mut cancelled = false;
    loop {
        if progress
            .try_wait()
            .map_err(|error| error.to_string())?
            .is_some()
            && transfer
                .try_wait()
                .map_err(|error| error.to_string())?
                .is_none()
        {
            cancelled = true;
            stop_group(transfer);
            break;
        }
        match output.recv_timeout(Duration::from_millis(200)) {
            Ok(line) => {
                tail.push(line.clone());
                if tail.len() > 12 {
                    tail.remove(0);
                }
                if !update_progress(progress, &line) {
                    cancelled = true;
                    stop_group(transfer);
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
    Ok(cancelled)
}
fn update_progress(progress: &mut Child, line: &str) -> bool {
    let stage = if line.contains("DISCOVER") {
        Some("30\n# Finding device\n")
    } else if line.contains("ASK") {
        Some("60\n# Waiting for acceptance\n")
    } else if line.contains("UPLOAD") {
        Some("90\n# Uploading\n")
    } else {
        None
    };
    let Some(stage) = stage else {
        return true;
    };
    !progress
        .stdin
        .as_mut()
        .is_some_and(|input| input.write_all(stage.as_bytes()).is_err())
}
