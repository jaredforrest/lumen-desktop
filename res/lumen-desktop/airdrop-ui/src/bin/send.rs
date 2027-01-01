use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[path = "send/discovery.rs"]
mod discovery;
#[path = "send/transfer.rs"]
mod transfer;
use discovery::select_peer;
use transfer::send;
fn message(kind: &str, body: &str) {
    let _ = Command::new("timeout")
        .args([
            "30",
            "zenity",
            &format!("--{kind}"),
            "--title=AirDrop",
            &format!("--text={body}"),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn progress(text: &str) -> Result<Child, String> {
    Command::new("zenity")
        .args([
            "--progress",
            "--pulsate",
            "--auto-close",
            "--title=AirDrop",
            &format!("--text={text}"),
            "--percentage=5",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())
}

fn streaming_child(command: &mut Command) -> Result<Child, String> {
    // A dedicated process group lets cancellation stop the transfer and descendants.
    // SAFETY: The pre-exec closure only starts a new session and reads errno on failure.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())
}

fn lines(child: &mut Child) -> Receiver<String> {
    let (send, receive) = mpsc::channel();
    if let Some(output) = child.stdout.take() {
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
    }
    receive
}

fn stop_group(child: &mut Child) {
    if !matches!(child.try_wait(), Ok(None)) {
        return;
    }
    // SAFETY: setsid made the still-unreaped transfer child the process group leader.
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGTERM);
    }
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // SAFETY: the wait loop returns on reaping or error, so the group ID cannot be recycled here.
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    let _ = child.wait();
}

fn lock(runtime: &Path) -> Result<Option<File>, String> {
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(runtime.join("lumen-airdrop-send.lock"))
        .map_err(|error| error.to_string())?;
    match file.try_lock() {
        Ok(()) => (),
        Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
        Err(std::fs::TryLockError::Error(error)) => return Err(error.to_string()),
    }
    Ok(Some(file))
}

fn run(paths: &[PathBuf]) -> Result<i32, String> {
    if paths.is_empty() || !paths.iter().all(|path| path.is_file()) {
        message(
            "error",
            "Select one or more files in Files before sending by AirDrop.",
        );
        return Ok(2);
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })));
    let Some(_lock) = lock(&runtime)? else {
        return Ok(0);
    };
    match select_peer()? {
        Some(address) => send(paths, &address),
        None => Ok(1),
    }
}

fn main() {
    let paths = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    let code = match run(&paths) {
        Ok(code) => code,
        Err(error) => {
            message("error", &format!("AirDrop could not start: {error}"));
            1
        }
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;
    use discovery::peers;
    use transfer::send_command;
    #[test]
    fn parses_only_named_peer_rows() {
        assert_eq!(
            peers(
                "AirDrop is available\nc6:6b:14:cd:8a:63  -55 dBm  [fe80::1%awdl0]:8770  iPhone\n"
            ),
            vec![("c6:6b:14:cd:8a:63".into(), "iPhone".into())]
        );
        assert!(peers("invalid  [fe80::1]:8770 iPhone").is_empty());
    }
    #[test]
    fn batch_uses_one_transfer() {
        let command = send_command(&["/tmp/a".into(), "/tmp/b".into()], "aa:bb:cc:dd:ee:ff");
        assert_eq!(
            command
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
            vec!["send-files", "aa:bb:cc:dd:ee:ff", "/tmp/a", "/tmp/b"]
        );
    }
}
